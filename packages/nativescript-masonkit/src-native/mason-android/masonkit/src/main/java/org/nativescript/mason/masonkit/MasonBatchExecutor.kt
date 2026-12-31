package org.nativescript.mason.masonkit

import android.content.Context
import android.view.View
import android.view.ViewGroup
import androidx.core.view.ViewCompat
import org.nativescript.mason.masonkit.enums.TextType
import org.nativescript.mason.masonkit.events.InputEvent
import org.nativescript.mason.masonkit.events.KeyboardEvent
import org.nativescript.mason.masonkit.events.PointerEvent
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.UUID

/**
 * Callback invoked for native events enabled on a node via [MasonBatchExecutor.OP_SET_EVENT_MASK].
 */
fun interface BatchEventListener {
  fun onEvent(nodeId: Int, eventType: String, payload: String?)
}

/**
 * Native Android executor for `MASON_BATCH_PROTOCOL v1` (`0x4D424154`, "MBAT").
 *
 * Maintains a dense, auto-growing `Array<Any?>` node table keyed by integer `nodeId` (zero boxing)
 * and executes all 15 protocol opcodes in a single JNI/JVM boundary crossing. Native event listeners
 * are strictly gated by [OP_SET_EVENT_MASK].
 */
class MasonBatchExecutor(initialCapacity: Int = 64) {

  private var entries: Array<Any?> = arrayOfNulls(initialCapacity.coerceAtLeast(16))
  private var eventMasks: IntArray = IntArray(entries.size)
  private var eventRegs: Array<EventRegistration?> = arrayOfNulls(entries.size)
  private var activeCount: Int = 0
  private var maxNodeId: Int = -1
  private var eventListener: BatchEventListener? = null
  private var scratchUtf8: ByteArray = ByteArray(256)

  private class EventRegistration(val mason: Mason, val node: Node?, val view: View?) {
    var clickId: UUID? = null
    var pointerIds: ArrayList<Pair<String, UUID>>? = null
    var hoverIds: ArrayList<Pair<String, UUID>>? = null
    var inputIds: ArrayList<Pair<String, UUID>>? = null
    var focusListener: View.OnFocusChangeListener? = null
    var scrollIds: ArrayList<Pair<String, UUID>>? = null
    var layoutListener: View.OnLayoutChangeListener? = null
    var keyIds: ArrayList<Pair<String, UUID>>? = null
  }

  /**
   * Executes a `MASON_BATCH_PROTOCOL v1` command buffer against this executor's node table.
   * Returns the number of commands executed (`>= 0`) or a negative `ERR_*` status code on protocol error.
   */
  fun execute(
    context: Context,
    mason: Mason,
    cmd: ByteBuffer,
    cmdLen: Int,
    strings: ByteBuffer?,
    strLen: Int
  ): Int {
    val sink = object : BatchSink {
      override fun onCreateNode(nodeId: Int, kind: Int, subkind: Int, nodeFlags: Int) {
        if (nodeId < 0) return
        val isAnonymous = (nodeFlags and NODE_FLAG_ANONYMOUS) != 0
        if (kind == KIND_FOREIGN) {
          // Preserve a previously registered foreign view; ensure its Mason node exists.
          val existing = getEntry(nodeId) as? View
          if (existing != null) {
            mason.nodeForView(existing)
          }
          return
        }
        detachListeners(nodeId)
        val created: Any = when (kind) {
          KIND_VIEW -> mason.createView(context)
          KIND_TEXT -> {
            val textType = if (subkind in 0 until TextType.entries.size) {
              TextType.entries[subkind]
            } else {
              TextType.None
            }
            mason.createTextView(context, textType, isAnonymous)
          }
          KIND_TEXT_NODE -> TextNode(mason)
          KIND_IMAGE -> mason.createImageView(context)
          KIND_SCROLL -> mason.createScrollView(context)
          KIND_BUTTON -> mason.createButton(context)
          KIND_INPUT -> {
            val inputType = if (subkind in 0 until Input.Type.entries.size) {
              Input.Type.entries[subkind]
            } else {
              Input.Type.Text
            }
            mason.createInput(context, inputType)
          }
          KIND_TEXT_AREA -> mason.createTextArea(context)
          KIND_LIST -> mason.createListView(context, isOrdered = subkind != 0)
          KIND_LI -> mason.createListItem(context)
          KIND_BR -> mason.createBr(context)
          else -> mason.createView(context)
        }
        putEntry(nodeId, created)
      }

      override fun onDestroyNode(nodeId: Int) {
        if (nodeId < 0 || nodeId >= entries.size) return
        val obj = entries[nodeId] ?: return
        detachListeners(nodeId)
        val node = extractNode(obj, mason, createIfMissing = false)
        if (node != null) {
          node.parent?.removeChild(node)
        } else if (obj is View) {
          (obj.parent as? ViewGroup)?.removeView(obj)
        }
        entries[nodeId] = null
        eventMasks[nodeId] = 0
        activeCount = (activeCount - 1).coerceAtLeast(0)
      }

      override fun onInsertChild(parentId: Int, childId: Int, index: Int) {
        val parentNode = extractNode(getEntry(parentId), mason, createIfMissing = true) ?: return
        val childNode = extractNode(getEntry(childId), mason, createIfMissing = true) ?: return
        if (index < 0) {
          parentNode.appendChild(childNode)
        } else {
          parentNode.addChildAt(childNode, index)
        }
      }

      override fun onRemoveChild(parentId: Int, childId: Int) {
        val parentNode = extractNode(getEntry(parentId), mason, createIfMissing = false) ?: return
        val childNode = extractNode(getEntry(childId), mason, createIfMissing = false) ?: return
        parentNode.removeChild(childNode)
      }

      override fun onWriteStyleBytes(nodeId: Int, styleOffset: Int, src: ByteBuffer, srcOffset: Int, byteLen: Int) {
        if (byteLen == 0) return
        val style = extractStyle(getEntry(nodeId), mason) ?: return
        val dst = style.writableValue
        var i = 0
        while (i + 4 <= byteLen) {
          dst.putInt(styleOffset + i, src.getInt(srcOffset + i))
          i += 4
        }
        while (i < byteLen) {
          dst.put(styleOffset + i, src.get(srcOffset + i))
          i++
        }
      }

      override fun onCommitStyle(nodeId: Int, lowLo: Int, lowHi: Int, highLo: Int, highHi: Int) {
        val obj = getEntry(nodeId) ?: return
        val low = (lowHi.toLong() shl 32) or (lowLo.toLong() and 0xFFFFFFFFL)
        val high = (highHi.toLong() shl 32) or (highLo.toLong() and 0xFFFFFFFFL)
        when (obj) {
          is Element -> obj.syncStyle(low, high)
          is View -> mason.syncStyleParts(obj, lowLo, lowHi, highLo, highHi)
          is Node -> obj.style.setStateFromHalves(low, high)
        }
      }

      override fun onApplyCssDecls(nodeId: Int, css: String) {
        if (css.isEmpty()) return
        val style = extractStyle(getEntry(nodeId), mason) ?: return
        style.configure { s ->
          HTMLParser.applyDeclarations(css, s)
        }
      }

      override fun onSetText(nodeId: Int, text: String) {
        when (val obj = getEntry(nodeId)) {
          is TextNode -> obj.data = text
          is TextContainer -> obj.engine.textContent = text
          is TextArea -> obj.value = text
          is Input -> obj.value = text
          is android.widget.TextView -> obj.text = text
        }
      }

      override fun onSetImageSrc(nodeId: Int, src: String) {
        val img = getEntry(nodeId) as? Img ?: return
        img.src = src
      }

      override fun onSetScrollOptions(
        nodeId: Int,
        scrollFlags: Int,
        scrollX: Float,
        scrollY: Float,
        applyScrollTo: Boolean
      ) {
        val scroll = getEntry(nodeId) as? TwoDScrollView ?: return
        val enableX = (scrollFlags and SCROLL_FLAG_X) != 0
        val enableY = (scrollFlags and SCROLL_FLAG_Y) != 0
        val showIndicator = (scrollFlags and SCROLL_FLAG_SHOW_INDICATOR) != 0
        scroll.enableScrollX = enableX
        scroll.enableScrollY = enableY
        scroll.isHorizontalScrollBarEnabled = showIndicator && enableX
        scroll.isVerticalScrollBarEnabled = showIndicator && enableY
        if (applyScrollTo) {
          scroll.scrollTo(scrollX.toInt(), scrollY.toInt())
        }
      }

      override fun onSetInputProp(nodeId: Int, propId: Int, intVal: Int, strVal: String) {
        val obj = getEntry(nodeId) ?: return
        val boolVal = intVal != 0
        when (propId) {
          INPUT_PROP_VALUE -> when (obj) {
            is Input -> obj.value = strVal
            is TextArea -> obj.value = strVal
            is android.widget.TextView -> obj.text = strVal
          }
          INPUT_PROP_PLACEHOLDER -> when (obj) {
            is Input -> obj.placeholder = strVal
            is TextArea -> obj.placeholder = strVal
            is android.widget.TextView -> obj.hint = strVal
          }
          INPUT_PROP_DISABLED -> {
            (obj as? View)?.isEnabled = !boolVal
            extractNode(obj, mason, createIfMissing = false)?.setPseudo(PseudoState.DISABLED, boolVal)
          }
          INPUT_PROP_READONLY -> when (obj) {
            is Input -> obj.readOnly = boolVal
            is TextArea -> obj.readOnly = boolVal
          }
          INPUT_PROP_SECURE -> {
            if (obj is Input) {
              if (boolVal) {
                obj.type = Input.Type.Password
              } else if (obj.type == Input.Type.Password) {
                obj.type = Input.Type.Text
              }
            }
          }
          INPUT_PROP_MULTILINE -> when (obj) {
            is Input -> obj.textInput.isSingleLine = !boolVal
            is TextArea -> obj.isSingleLine = !boolVal
          }
          INPUT_PROP_MAX_LENGTH -> {
            val maxLen = if (intVal == 0xFFFF) -1 else intVal
            when (obj) {
              is Input -> obj.maxLength = maxLen
              is TextArea -> obj.maxLength = maxLen
            }
          }
          INPUT_PROP_CHECKED -> {
            if (obj is Input) {
              obj.checked = boolVal
            }
          }
          INPUT_PROP_FOCUS -> {
            val view = obj as? View
            if (view != null) {
              if (boolVal) view.requestFocus() else view.clearFocus()
            }
          }
        }
      }

      override fun onSetEventMask(nodeId: Int, eventMask: Int) {
        updateEventMask(nodeId, eventMask, mason)
      }

      override fun onLayoutRoot(nodeId: Int, availWidth: Float, availHeight: Float, dpiScale: Float) {
        if (dpiScale > 0f && dpiScale.isFinite() && dpiScale != mason.scale) {
          mason.setDeviceScale(dpiScale)
        }
        val element = getEntry(nodeId) as? Element ?: return
        val w = if (availWidth < 0f || availWidth.isNaN()) AvailableSpace.MaxContent.value else availWidth
        val h = if (availHeight < 0f || availHeight.isNaN()) AvailableSpace.MaxContent.value else availHeight
        val tree = element.computeAndLayout(w, h)
        element.applyLayoutFlat(element.node, tree)
      }

      override fun onSetPseudoState(nodeId: Int, pseudoMask: Int) {
        val node = extractNode(getEntry(nodeId), mason, createIfMissing = false) ?: return
        node.setPseudoMask(pseudoMask)
      }

      override fun onSetAria(nodeId: Int, propId: Int, value: String) {
        val obj = getEntry(nodeId) ?: return
        val view = obj as? View
        val node = extractNode(obj, mason, createIfMissing = false)
        when (propId) {
          ARIA_LABEL -> view?.contentDescription = value
          ARIA_ROLE -> {
            node?.htmlAttributes?.put("role", value)
            if (view != null) {
              ViewCompat.setAccessibilityHeading(view, value.equals("heading", ignoreCase = true))
            }
          }
          ARIA_CHECKED -> node?.htmlAttributes?.put("aria-checked", value)
          ARIA_DISABLED -> {
            val disabled = value.equals("true", ignoreCase = true) || value == "1"
            view?.isEnabled = !disabled
            node?.htmlAttributes?.put("aria-disabled", value)
          }
          ARIA_EXPANDED -> node?.htmlAttributes?.put("aria-expanded", value)
          ARIA_HIDDEN -> {
            if (view != null) {
              val hidden = value.equals("true", ignoreCase = true) || value == "1"
              view.importantForAccessibility = if (hidden) {
                View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
              } else {
                View.IMPORTANT_FOR_ACCESSIBILITY_AUTO
              }
            }
          }
          ARIA_SELECTED -> view?.isSelected = value.equals("true", ignoreCase = true) || value == "1"
          ARIA_LIVE -> {
            if (view != null) {
              val mode = when (value.lowercase()) {
                "assertive" -> ViewCompat.ACCESSIBILITY_LIVE_REGION_ASSERTIVE
                "polite" -> ViewCompat.ACCESSIBILITY_LIVE_REGION_POLITE
                else -> ViewCompat.ACCESSIBILITY_LIVE_REGION_NONE
              }
              ViewCompat.setAccessibilityLiveRegion(view, mode)
            }
          }
          ARIA_VALUE_MIN -> node?.htmlAttributes?.put("aria-valuemin", value)
          ARIA_VALUE_MAX -> node?.htmlAttributes?.put("aria-valuemax", value)
          ARIA_VALUE_NOW -> node?.htmlAttributes?.put("aria-valuenow", value)
          ARIA_VALUE_TEXT -> {
            node?.htmlAttributes?.put("aria-valuetext", value)
            if (view != null) {
              ViewCompat.setStateDescription(view, value)
            }
          }
          else -> node?.htmlAttributes?.put("aria-$propId", value)
        }
      }
    }

    return decodeBatch(cmd, cmdLen, strings, strLen, sink)
  }

  /** Returns the Android [View] registered under [nodeId], or null for missing / non-View entries. */
  fun getView(nodeId: Int): View? {
    if (nodeId < 0 || nodeId >= entries.size) return null
    return entries[nodeId] as? View
  }

  /** Returns the Mason [Node] associated with [nodeId], if present. */
  fun getNode(nodeId: Int): Node? {
    if (nodeId < 0 || nodeId >= entries.size) return null
    return when (val obj = entries[nodeId]) {
      is Element -> obj.node
      is Node -> obj
      else -> null
    }
  }

  /** Registers an externally created Android [View] (foreign view) at [nodeId]. */
  fun registerForeignView(nodeId: Int, view: View) {
    if (nodeId < 0) return
    detachListeners(nodeId)
    putEntry(nodeId, view)
  }

  /**
   * Copies `[x, y, width, height]` for [nodeId] into [out] (length >= 4).
   * Returns true if the node exists and [out] was populated.
   */
  fun getRect(nodeId: Int, out: FloatArray): Boolean {
    if (out.size < 4 || nodeId < 0 || nodeId >= entries.size) return false
    val obj = entries[nodeId] ?: return false
    val node = when (obj) {
      is Element -> obj.node
      is Node -> obj
      else -> null
    }
    if (node != null && node.layoutTreeRef.nodeCount > 0) {
      out[0] = node.computedX
      out[1] = node.computedY
      out[2] = node.computedWidth
      out[3] = node.computedHeight
      return true
    }
    val view = obj as? View ?: return false
    out[0] = view.left.toFloat()
    out[1] = view.top.toFloat()
    out[2] = view.width.toFloat()
    out[3] = view.height.toFloat()
    return true
  }

  /** Sets or clears the unified listener for events gated by [OP_SET_EVENT_MASK]. */
  fun setEventListener(cb: BatchEventListener?) {
    eventListener = cb
  }

  /** Detaches all registered event listeners and empties the dense node table. */
  fun clear() {
    val limit = minOf(maxNodeId + 1, entries.size)
    for (id in 0 until limit) {
      if (eventRegs[id] != null) {
        detachListeners(id)
      }
      entries[id] = null
      eventMasks[id] = 0
    }
    activeCount = 0
    maxNodeId = -1
  }

  internal fun activeNodeCount(): Int = activeCount
  internal fun tableCapacity(): Int = entries.size
  internal fun currentEventMask(nodeId: Int): Int =
    if (nodeId in eventMasks.indices) eventMasks[nodeId] else 0

  private fun ensureCapacity(nodeId: Int) {
    if (nodeId < entries.size) return
    var nextSize = entries.size * 2
    while (nextSize <= nodeId) {
      nextSize *= 2
    }
    entries = entries.copyOf(nextSize)
    eventMasks = eventMasks.copyOf(nextSize)
    eventRegs = eventRegs.copyOf(nextSize)
  }

  private fun putEntry(nodeId: Int, entry: Any) {
    ensureCapacity(nodeId)
    if (entries[nodeId] == null) {
      activeCount++
    }
    entries[nodeId] = entry
    if (nodeId > maxNodeId) {
      maxNodeId = nodeId
    }
  }

  private fun getEntry(nodeId: Int): Any? {
    if (nodeId < 0 || nodeId >= entries.size) return null
    return entries[nodeId]
  }

  private fun extractNode(obj: Any?, mason: Mason, createIfMissing: Boolean): Node? = when (obj) {
    is Element -> obj.node
    is Node -> obj
    is View -> if (createIfMissing) mason.nodeForView(obj) else mason.foreignNode(obj)
    else -> null
  }

  private fun extractStyle(obj: Any?, mason: Mason): Style? = when (obj) {
    is Element -> obj.style
    is Node -> obj.style
    is View -> mason.nodeForView(obj).style
    else -> null
  }

  private fun updateEventMask(nodeId: Int, newMask: Int, mason: Mason) {
    if (nodeId < 0) return
    val obj = getEntry(nodeId) ?: return
    ensureCapacity(nodeId)
    val oldMask = eventMasks[nodeId]
    if (oldMask == newMask) return

    val turnedOn = newMask and oldMask.inv()
    val turnedOff = oldMask and newMask.inv()

    val element = obj as? Element
    val view = obj as? View
    val node = extractNode(obj, mason, createIfMissing = true)

    val reg = eventRegs[nodeId] ?: if (newMask != 0) {
      EventRegistration(mason, node, view).also { eventRegs[nodeId] = it }
    } else {
      null
    }

    if (reg != null) {
      // bit0: tap/click
      if ((turnedOn and EVENT_TAP) != 0) {
        if (element != null) {
          reg.clickId = element.addEventListener("click") {
            eventListener?.onEvent(nodeId, "click", null)
          }
        } else if (view != null) {
          view.isClickable = true
          view.setOnClickListener {
            eventListener?.onEvent(nodeId, "click", null)
          }
        }
      } else if ((turnedOff and EVENT_TAP) != 0) {
        reg.clickId?.let { id ->
          if (node != null) mason.removeEventListener(node, "click", id)
          reg.clickId = null
        }
        if (element == null && view != null) {
          view.setOnClickListener(null)
        }
      }

      // bit1: pointer
      if ((turnedOn and EVENT_POINTER) != 0 && element != null) {
        val list = ArrayList<Pair<String, UUID>>(4)
        for (type in POINTER_EVENT_TYPES) {
          val id = element.addEventListener(type) { ev ->
            val pe = ev as? PointerEvent
            val payload = if (pe != null) "${pe.clientX},${pe.clientY},${pe.pointerId}" else null
            eventListener?.onEvent(nodeId, type, payload)
          }
          list.add(type to id)
        }
        reg.pointerIds = list
      } else if ((turnedOff and EVENT_POINTER) != 0) {
        reg.pointerIds?.forEach { (type, id) ->
          if (node != null) mason.removeEventListener(node, type, id)
        }
        reg.pointerIds = null
      }

      // bit2: hover
      if ((turnedOn and EVENT_HOVER) != 0 && element != null) {
        val list = ArrayList<Pair<String, UUID>>(4)
        for (type in HOVER_EVENT_TYPES) {
          val id = element.addEventListener(type) { ev ->
            val pe = ev as? PointerEvent
            val payload = if (pe != null) "${pe.clientX},${pe.clientY},${pe.pointerId}" else null
            eventListener?.onEvent(nodeId, type, payload)
          }
          list.add(type to id)
        }
        reg.hoverIds = list
      } else if ((turnedOff and EVENT_HOVER) != 0) {
        reg.hoverIds?.forEach { (type, id) ->
          if (node != null) mason.removeEventListener(node, type, id)
        }
        reg.hoverIds = null
      }

      // bit3: input/change
      if ((turnedOn and EVENT_INPUT) != 0 && element != null) {
        val list = ArrayList<Pair<String, UUID>>(2)
        for (type in INPUT_EVENT_TYPES) {
          val id = element.addEventListener(type) { ev ->
            val payload = (ev as? InputEvent)?.data
              ?: (obj as? Input)?.value
              ?: (obj as? TextArea)?.value
            eventListener?.onEvent(nodeId, type, payload)
          }
          list.add(type to id)
        }
        reg.inputIds = list
      } else if ((turnedOff and EVENT_INPUT) != 0) {
        reg.inputIds?.forEach { (type, id) ->
          if (node != null) mason.removeEventListener(node, type, id)
        }
        reg.inputIds = null
      }

      // bit4: focus/blur
      if ((turnedOn and EVENT_FOCUS) != 0 && view != null) {
        val listener = View.OnFocusChangeListener { _, hasFocus ->
          eventListener?.onEvent(nodeId, if (hasFocus) "focus" else "blur", null)
        }
        reg.focusListener = listener
        view.onFocusChangeListener = listener
      } else if ((turnedOff and EVENT_FOCUS) != 0) {
        if (view != null && reg.focusListener != null && view.onFocusChangeListener === reg.focusListener) {
          view.onFocusChangeListener = null
        }
        reg.focusListener = null
      }

      // bit5: scroll
      if ((turnedOn and EVENT_SCROLL) != 0 && element != null) {
        val list = ArrayList<Pair<String, UUID>>(2)
        for (type in SCROLL_EVENT_TYPES) {
          val id = element.addEventListener(type) {
            val sx = view?.scrollX ?: 0
            val sy = view?.scrollY ?: 0
            eventListener?.onEvent(nodeId, type, "$sx,$sy")
          }
          list.add(type to id)
        }
        reg.scrollIds = list
      } else if ((turnedOff and EVENT_SCROLL) != 0) {
        reg.scrollIds?.forEach { (type, id) ->
          if (node != null) mason.removeEventListener(node, type, id)
        }
        reg.scrollIds = null
      }

      // bit6: layout
      if ((turnedOn and EVENT_LAYOUT) != 0 && view != null) {
        val listener = View.OnLayoutChangeListener { _, left, top, right, bottom, oldLeft, oldTop, oldRight, oldBottom ->
          if (left != oldLeft || top != oldTop || right != oldRight || bottom != oldBottom) {
            eventListener?.onEvent(nodeId, "layout", "$left,$top,${right - left},${bottom - top}")
          }
        }
        reg.layoutListener = listener
        view.addOnLayoutChangeListener(listener)
      } else if ((turnedOff and EVENT_LAYOUT) != 0) {
        reg.layoutListener?.let { view?.removeOnLayoutChangeListener(it) }
        reg.layoutListener = null
      }

      // bit7: key
      if ((turnedOn and EVENT_KEY) != 0 && element != null) {
        val list = ArrayList<Pair<String, UUID>>(2)
        for (type in KEY_EVENT_TYPES) {
          val id = element.addEventListener(type) { ev ->
            val key = (ev as? KeyboardEvent)?.key
            eventListener?.onEvent(nodeId, type, key)
          }
          list.add(type to id)
        }
        reg.keyIds = list
      } else if ((turnedOff and EVENT_KEY) != 0) {
        reg.keyIds?.forEach { (type, id) ->
          if (node != null) mason.removeEventListener(node, type, id)
        }
        reg.keyIds = null
      }

      if (newMask == 0) {
        eventRegs[nodeId] = null
      }
    }

    eventMasks[nodeId] = newMask
  }

  private fun detachListeners(nodeId: Int) {
    if (nodeId < 0 || nodeId >= eventRegs.size) return
    val reg = eventRegs[nodeId] ?: return
    val mason = reg.mason
    val node = reg.node
    val view = reg.view
    reg.clickId?.let { if (node != null) mason.removeEventListener(node, "click", it) }
    reg.pointerIds?.forEach { (t, id) -> if (node != null) mason.removeEventListener(node, t, id) }
    reg.hoverIds?.forEach { (t, id) -> if (node != null) mason.removeEventListener(node, t, id) }
    reg.inputIds?.forEach { (t, id) -> if (node != null) mason.removeEventListener(node, t, id) }
    if (view != null && reg.focusListener != null && view.onFocusChangeListener === reg.focusListener) {
      view.onFocusChangeListener = null
    }
    reg.scrollIds?.forEach { (t, id) -> if (node != null) mason.removeEventListener(node, t, id) }
    reg.layoutListener?.let { view?.removeOnLayoutChangeListener(it) }
    reg.keyIds?.forEach { (t, id) -> if (node != null) mason.removeEventListener(node, t, id) }
    eventRegs[nodeId] = null
    eventMasks[nodeId] = 0
  }

  private fun decodeUtf8Slice(strings: ByteBuffer?, strLen: Int, offset: Int, len: Int): String? {
    if (len == 0) return ""
    if (strings == null || offset < 0 || len < 0) return null
    val effectiveLimit = minOf(strLen, strings.limit())
    if (offset.toLong() + len.toLong() > effectiveLimit.toLong()) return null
    if (strings.hasArray()) {
      return String(strings.array(), strings.arrayOffset() + offset, len, Charsets.UTF_8)
    }
    if (len > scratchUtf8.size) {
      scratchUtf8 = ByteArray(maxOf(len, scratchUtf8.size * 2))
    }
    val dup = strings.duplicate()
    dup.position(offset)
    dup.get(scratchUtf8, 0, len)
    return String(scratchUtf8, 0, len, Charsets.UTF_8)
  }

  /**
   * Internal protocol decoder/validator decoupled from Android Views so JVM unit tests can
   * validate every opcode, header check, alignment rule, and error code directly.
   */
  internal interface BatchSink {
    fun onCreateNode(nodeId: Int, kind: Int, subkind: Int, nodeFlags: Int)
    fun onDestroyNode(nodeId: Int)
    fun onInsertChild(parentId: Int, childId: Int, index: Int)
    fun onRemoveChild(parentId: Int, childId: Int)
    fun onWriteStyleBytes(nodeId: Int, styleOffset: Int, src: ByteBuffer, srcOffset: Int, byteLen: Int)
    fun onCommitStyle(nodeId: Int, lowLo: Int, lowHi: Int, highLo: Int, highHi: Int)
    fun onApplyCssDecls(nodeId: Int, css: String)
    fun onSetText(nodeId: Int, text: String)
    fun onSetImageSrc(nodeId: Int, src: String)
    fun onSetScrollOptions(nodeId: Int, scrollFlags: Int, scrollX: Float, scrollY: Float, applyScrollTo: Boolean)
    fun onSetInputProp(nodeId: Int, propId: Int, intVal: Int, strVal: String)
    fun onSetEventMask(nodeId: Int, eventMask: Int)
    fun onLayoutRoot(nodeId: Int, availWidth: Float, availHeight: Float, dpiScale: Float)
    fun onSetPseudoState(nodeId: Int, pseudoMask: Int)
    fun onSetAria(nodeId: Int, propId: Int, value: String)
  }

  internal fun decodeBatch(
    cmd: ByteBuffer,
    cmdLen: Int,
    strings: ByteBuffer?,
    strLen: Int,
    sink: BatchSink
  ): Int {
    if (cmdLen < HEADER_SIZE || cmdLen > cmd.limit()) return ERR_INVALID_HEADER
    if ((cmdLen and 3) != 0) return ERR_UNALIGNED

    val buf = if (cmd.order() == ByteOrder.LITTLE_ENDIAN) {
      cmd
    } else {
      cmd.duplicate().order(ByteOrder.LITTLE_ENDIAN)
    }

    val magic = buf.getInt(0)
    if (magic != MAGIC) return ERR_INVALID_HEADER
    val version = buf.getShort(4).toInt() and 0xFFFF
    if (version != VERSION) return ERR_UNSUPPORTED_VERSION

    var pos = HEADER_SIZE
    var executed = 0

    while (pos < cmdLen) {
      if (pos + RECORD_HEADER_SIZE > cmdLen) return ERR_TRUNCATED

      val opcode = buf.get(pos).toInt() and 0xFF
      // val flags = buf.get(pos + 1).toInt() and 0xFF
      val extra = buf.getShort(pos + 2).toInt() and 0xFFFF
      val nodeId = buf.getInt(pos + 4)
      pos += RECORD_HEADER_SIZE

      when (opcode) {
        OP_CREATE_NODE -> {
          if (pos + 4 > cmdLen) return ERR_TRUNCATED
          val kind = buf.get(pos).toInt() and 0xFF
          val subkind = buf.get(pos + 1).toInt() and 0xFF
          val nodeFlags = buf.getShort(pos + 2).toInt() and 0xFFFF
          pos += 4
          sink.onCreateNode(nodeId, kind, subkind, nodeFlags)
        }

        OP_DESTROY_NODE -> {
          sink.onDestroyNode(nodeId)
        }

        OP_INSERT_CHILD -> {
          if (pos + 8 > cmdLen) return ERR_TRUNCATED
          val childId = buf.getInt(pos)
          val index = buf.getInt(pos + 4)
          pos += 8
          sink.onInsertChild(nodeId, childId, index)
        }

        OP_REMOVE_CHILD -> {
          if (pos + 4 > cmdLen) return ERR_TRUNCATED
          val childId = buf.getInt(pos)
          pos += 4
          sink.onRemoveChild(nodeId, childId)
        }

        OP_WRITE_STYLE_BYTES -> {
          if (pos + 4 > cmdLen) return ERR_TRUNCATED
          val styleOffset = buf.getShort(pos).toInt() and 0xFFFF
          val byteLen = buf.getShort(pos + 2).toInt() and 0xFFFF
          pos += 4
          val padded = (byteLen + 3) and 3.inv()
          if (pos + padded > cmdLen) return ERR_TRUNCATED
          if (styleOffset + byteLen > StyleKeys.STYLE_BUFFER_SIZE) return ERR_INVALID_STYLE_RANGE
          sink.onWriteStyleBytes(nodeId, styleOffset, buf, pos, byteLen)
          pos += padded
        }

        OP_COMMIT_STYLE -> {
          if (pos + 16 > cmdLen) return ERR_TRUNCATED
          val lowLo = buf.getInt(pos)
          val lowHi = buf.getInt(pos + 4)
          val highLo = buf.getInt(pos + 8)
          val highHi = buf.getInt(pos + 12)
          pos += 16
          sink.onCommitStyle(nodeId, lowLo, lowHi, highLo, highHi)
        }

        OP_APPLY_CSS_DECLS -> {
          if (pos + 8 > cmdLen) return ERR_TRUNCATED
          val strOffset = buf.getInt(pos)
          val sLen = buf.getInt(pos + 4)
          pos += 8
          val css = decodeUtf8Slice(strings, strLen, strOffset, sLen) ?: return ERR_INVALID_STRING
          sink.onApplyCssDecls(nodeId, css)
        }

        OP_SET_TEXT -> {
          if (pos + 8 > cmdLen) return ERR_TRUNCATED
          val strOffset = buf.getInt(pos)
          val sLen = buf.getInt(pos + 4)
          pos += 8
          val text = decodeUtf8Slice(strings, strLen, strOffset, sLen) ?: return ERR_INVALID_STRING
          sink.onSetText(nodeId, text)
        }

        OP_SET_IMAGE_SRC -> {
          if (pos + 8 > cmdLen) return ERR_TRUNCATED
          val strOffset = buf.getInt(pos)
          val sLen = buf.getInt(pos + 4)
          pos += 8
          val src = decodeUtf8Slice(strings, strLen, strOffset, sLen) ?: return ERR_INVALID_STRING
          sink.onSetImageSrc(nodeId, src)
        }

        OP_SET_SCROLL_OPTIONS -> {
          if (pos + 12 > cmdLen) return ERR_TRUNCATED
          val scrollFlags = buf.getInt(pos)
          val scrollX = buf.getFloat(pos + 4)
          val scrollY = buf.getFloat(pos + 8)
          pos += 12
          sink.onSetScrollOptions(nodeId, scrollFlags, scrollX, scrollY, (extra and SCROLL_EXTRA_APPLY_SCROLL_TO) != 0)
        }

        OP_SET_INPUT_PROP -> {
          if (pos + 12 > cmdLen) return ERR_TRUNCATED
          val propId = buf.getShort(pos).toInt() and 0xFFFF
          val intVal = buf.getShort(pos + 2).toInt() and 0xFFFF
          val strOffset = buf.getInt(pos + 4)
          val sLen = buf.getInt(pos + 8)
          pos += 12
          val strVal = decodeUtf8Slice(strings, strLen, strOffset, sLen) ?: return ERR_INVALID_STRING
          sink.onSetInputProp(nodeId, propId, intVal, strVal)
        }

        OP_SET_EVENT_MASK -> {
          if (pos + 4 > cmdLen) return ERR_TRUNCATED
          val eventMask = buf.getInt(pos)
          pos += 4
          sink.onSetEventMask(nodeId, eventMask)
        }

        OP_LAYOUT_ROOT -> {
          if (pos + 12 > cmdLen) return ERR_TRUNCATED
          val availWidth = buf.getFloat(pos)
          val availHeight = buf.getFloat(pos + 4)
          val dpiScale = buf.getFloat(pos + 8)
          pos += 12
          sink.onLayoutRoot(nodeId, availWidth, availHeight, dpiScale)
        }

        OP_SET_PSEUDO_STATE -> {
          if (pos + 4 > cmdLen) return ERR_TRUNCATED
          val pseudoMask = buf.getShort(pos).toInt() and 0xFFFF
          // pos + 2 is u16 reserved
          pos += 4
          sink.onSetPseudoState(nodeId, pseudoMask)
        }

        OP_SET_ARIA -> {
          if (pos + 12 > cmdLen) return ERR_TRUNCATED
          val propId = buf.getShort(pos).toInt() and 0xFFFF
          // pos + 2 is u16 reserved
          val strOffset = buf.getInt(pos + 4)
          val sLen = buf.getInt(pos + 8)
          pos += 12
          val value = decodeUtf8Slice(strings, strLen, strOffset, sLen) ?: return ERR_INVALID_STRING
          sink.onSetAria(nodeId, propId, value)
        }

        else -> return ERR_UNKNOWN_OPCODE
      }

      executed++
    }

    return executed
  }

  companion object {
    const val MAGIC: Int = 0x4D424154 // "MBAT"
    const val VERSION: Int = 1
    const val HEADER_SIZE: Int = 8
    const val RECORD_HEADER_SIZE: Int = 8

    // Opcodes (MASON_BATCH_PROTOCOL v1)
    const val OP_CREATE_NODE: Int = 0x01
    const val OP_DESTROY_NODE: Int = 0x02
    const val OP_INSERT_CHILD: Int = 0x03
    const val OP_REMOVE_CHILD: Int = 0x04
    const val OP_WRITE_STYLE_BYTES: Int = 0x05
    const val OP_COMMIT_STYLE: Int = 0x06
    const val OP_APPLY_CSS_DECLS: Int = 0x07
    const val OP_SET_TEXT: Int = 0x08
    const val OP_SET_IMAGE_SRC: Int = 0x09
    const val OP_SET_SCROLL_OPTIONS: Int = 0x0A
    const val OP_SET_INPUT_PROP: Int = 0x0B
    const val OP_SET_EVENT_MASK: Int = 0x0C
    const val OP_LAYOUT_ROOT: Int = 0x0D
    const val OP_SET_PSEUDO_STATE: Int = 0x0E
    const val OP_SET_ARIA: Int = 0x0F

    // Node kinds
    const val KIND_VIEW: Int = 0
    const val KIND_TEXT: Int = 1
    const val KIND_TEXT_NODE: Int = 2
    const val KIND_IMAGE: Int = 3
    const val KIND_SCROLL: Int = 4
    const val KIND_BUTTON: Int = 5
    const val KIND_INPUT: Int = 6
    const val KIND_TEXT_AREA: Int = 7
    const val KIND_LIST: Int = 8
    const val KIND_LI: Int = 9
    const val KIND_BR: Int = 10
    const val KIND_FOREIGN: Int = 11

    // Node flags
    const val NODE_FLAG_ANONYMOUS: Int = 1 shl 0

    // Scroll flags & extra
    const val SCROLL_FLAG_X: Int = 1 shl 0
    const val SCROLL_FLAG_Y: Int = 1 shl 1
    const val SCROLL_FLAG_SHOW_INDICATOR: Int = 1 shl 2
    const val SCROLL_EXTRA_APPLY_SCROLL_TO: Int = 1 shl 0

    // Input prop IDs
    const val INPUT_PROP_VALUE: Int = 1
    const val INPUT_PROP_PLACEHOLDER: Int = 2
    const val INPUT_PROP_DISABLED: Int = 3
    const val INPUT_PROP_READONLY: Int = 4
    const val INPUT_PROP_SECURE: Int = 5
    const val INPUT_PROP_MULTILINE: Int = 6
    const val INPUT_PROP_MAX_LENGTH: Int = 7
    const val INPUT_PROP_CHECKED: Int = 8
    const val INPUT_PROP_FOCUS: Int = 9

    // Event mask bits
    const val EVENT_TAP: Int = 1 shl 0
    const val EVENT_POINTER: Int = 1 shl 1
    const val EVENT_HOVER: Int = 1 shl 2
    const val EVENT_INPUT: Int = 1 shl 3
    const val EVENT_FOCUS: Int = 1 shl 4
    const val EVENT_SCROLL: Int = 1 shl 5
    const val EVENT_LAYOUT: Int = 1 shl 6
    const val EVENT_KEY: Int = 1 shl 7

    // ARIA prop IDs (shared MasonBatchAriaProp v1)
    const val ARIA_LABEL: Int = 1
    const val ARIA_ROLE: Int = 2
    const val ARIA_CHECKED: Int = 3
    const val ARIA_DISABLED: Int = 4
    const val ARIA_EXPANDED: Int = 5
    const val ARIA_HIDDEN: Int = 6
    const val ARIA_SELECTED: Int = 7
    const val ARIA_LIVE: Int = 8
    const val ARIA_VALUE_MIN: Int = 9
    const val ARIA_VALUE_MAX: Int = 10
    const val ARIA_VALUE_NOW: Int = 11
    const val ARIA_VALUE_TEXT: Int = 12

    // Error status codes
    const val ERR_INVALID_HEADER: Int = -1
    const val ERR_UNSUPPORTED_VERSION: Int = -2
    const val ERR_UNALIGNED: Int = -3
    const val ERR_TRUNCATED: Int = -4
    const val ERR_UNKNOWN_OPCODE: Int = -5
    const val ERR_INVALID_STRING: Int = -6
    const val ERR_INVALID_STYLE_RANGE: Int = -7

    private val POINTER_EVENT_TYPES = arrayOf("pointerdown", "pointermove", "pointerup", "pointercancel")
    private val HOVER_EVENT_TYPES = arrayOf("pointerenter", "pointerleave", "pointerover", "pointerout")
    private val INPUT_EVENT_TYPES = arrayOf("input", "change")
    private val SCROLL_EVENT_TYPES = arrayOf("scroll", "scrollend")
    private val KEY_EVENT_TYPES = arrayOf("keydown", "keyup")

    /** Default singleton executor used by the static [exec] entry point. */
    @JvmStatic
    val shared: MasonBatchExecutor = MasonBatchExecutor()

    /**
     * Static entry point executing a `MASON_BATCH_PROTOCOL v1` buffer against [shared].
     * Returns the number of commands executed (`>= 0`) or a negative `ERR_*` status code.
     */
    @JvmStatic
    fun exec(
      context: Context,
      mason: Mason,
      cmd: ByteBuffer,
      cmdLen: Int,
      strings: ByteBuffer?,
      strLen: Int
    ): Int = shared.execute(context, mason, cmd, cmdLen, strings, strLen)
  }
}
