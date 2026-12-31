package org.nativescript.mason.masonkit

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

class MasonBatchExecutorTest {

  private class BatchWriter {
    private val cmd = ByteArrayOutputStream()
    private val str = ByteArrayOutputStream()

    init {
      writeHeader(MasonBatchExecutor.MAGIC, MasonBatchExecutor.VERSION, 0)
    }

    fun resetWithHeader(magic: Int, version: Int, reserved: Int = 0) {
      cmd.reset()
      writeHeader(magic, version, reserved)
    }

    private fun writeHeader(magic: Int, version: Int, reserved: Int) {
      putInt(magic)
      putShort(version)
      putShort(reserved)
    }

    private fun putByte(v: Int) = cmd.write(v and 0xFF)
    private fun putShort(v: Int) {
      cmd.write(v and 0xFF)
      cmd.write((v ushr 8) and 0xFF)
    }
    private fun putInt(v: Int) {
      cmd.write(v and 0xFF)
      cmd.write((v ushr 8) and 0xFF)
      cmd.write((v ushr 16) and 0xFF)
      cmd.write((v ushr 24) and 0xFF)
    }
    private fun putFloat(v: Float) = putInt(java.lang.Float.floatToRawIntBits(v))

    fun intern(s: String): Pair<Int, Int> {
      val bytes = s.toByteArray(Charsets.UTF_8)
      val off = str.size()
      str.write(bytes)
      return off to bytes.size
    }

    fun recordHeader(opcode: Int, nodeId: Int, flags: Int = 0, extra: Int = 0) {
      putByte(opcode)
      putByte(flags)
      putShort(extra)
      putInt(nodeId)
    }

    fun createNode(nodeId: Int, kind: Int, subkind: Int = 0, nodeFlags: Int = 0) {
      recordHeader(MasonBatchExecutor.OP_CREATE_NODE, nodeId)
      putByte(kind)
      putByte(subkind)
      putShort(nodeFlags)
    }

    fun destroyNode(nodeId: Int) {
      recordHeader(MasonBatchExecutor.OP_DESTROY_NODE, nodeId)
    }

    fun insertChild(parentId: Int, childId: Int, index: Int = -1) {
      recordHeader(MasonBatchExecutor.OP_INSERT_CHILD, parentId)
      putInt(childId)
      putInt(index)
    }

    fun removeChild(parentId: Int, childId: Int) {
      recordHeader(MasonBatchExecutor.OP_REMOVE_CHILD, parentId)
      putInt(childId)
    }

    fun writeStyleBytes(nodeId: Int, styleOffset: Int, bytes: ByteArray) {
      recordHeader(MasonBatchExecutor.OP_WRITE_STYLE_BYTES, nodeId)
      putShort(styleOffset)
      putShort(bytes.size)
      cmd.write(bytes)
      val pad = ((bytes.size + 3) and 3.inv()) - bytes.size
      repeat(pad) { putByte(0) }
    }

    fun commitStyle(nodeId: Int, lowLo: Int, lowHi: Int, highLo: Int, highHi: Int) {
      recordHeader(MasonBatchExecutor.OP_COMMIT_STYLE, nodeId)
      putInt(lowLo)
      putInt(lowHi)
      putInt(highLo)
      putInt(highHi)
    }

    fun applyCssDecls(nodeId: Int, css: String) {
      val (off, len) = intern(css)
      recordHeader(MasonBatchExecutor.OP_APPLY_CSS_DECLS, nodeId)
      putInt(off)
      putInt(len)
    }

    fun setText(nodeId: Int, text: String) {
      val (off, len) = intern(text)
      recordHeader(MasonBatchExecutor.OP_SET_TEXT, nodeId)
      putInt(off)
      putInt(len)
    }

    fun setImageSrc(nodeId: Int, src: String) {
      val (off, len) = intern(src)
      recordHeader(MasonBatchExecutor.OP_SET_IMAGE_SRC, nodeId)
      putInt(off)
      putInt(len)
    }

    fun setScrollOptions(nodeId: Int, flags: Int, x: Float, y: Float, applyScrollTo: Boolean) {
      recordHeader(
        MasonBatchExecutor.OP_SET_SCROLL_OPTIONS,
        nodeId,
        extra = if (applyScrollTo) MasonBatchExecutor.SCROLL_EXTRA_APPLY_SCROLL_TO else 0
      )
      putInt(flags)
      putFloat(x)
      putFloat(y)
    }

    fun setInputProp(nodeId: Int, propId: Int, intVal: Int = 0, strVal: String? = null) {
      val (off, len) = if (strVal != null) intern(strVal) else (0 to 0)
      recordHeader(MasonBatchExecutor.OP_SET_INPUT_PROP, nodeId)
      putShort(propId)
      putShort(intVal)
      putInt(off)
      putInt(len)
    }

    fun setEventMask(nodeId: Int, mask: Int) {
      recordHeader(MasonBatchExecutor.OP_SET_EVENT_MASK, nodeId)
      putInt(mask)
    }

    fun layoutRoot(nodeId: Int, availWidth: Float, availHeight: Float, dpiScale: Float) {
      recordHeader(MasonBatchExecutor.OP_LAYOUT_ROOT, nodeId)
      putFloat(availWidth)
      putFloat(availHeight)
      putFloat(dpiScale)
    }

    fun setPseudoState(nodeId: Int, mask: Int) {
      recordHeader(MasonBatchExecutor.OP_SET_PSEUDO_STATE, nodeId)
      putShort(mask)
      putShort(0)
    }

    fun setAria(nodeId: Int, propId: Int, value: String) {
      val (off, len) = intern(value)
      recordHeader(MasonBatchExecutor.OP_SET_ARIA, nodeId)
      putShort(propId)
      putShort(0)
      putInt(off)
      putInt(len)
    }

    fun appendRawByte(b: Int) = putByte(b)

    fun build(direct: Boolean = false): Pair<ByteBuffer, ByteBuffer> {
      val cb = cmd.toByteArray()
      val sb = str.toByteArray()
      val cmdBuf = if (direct) {
        ByteBuffer.allocateDirect(cb.size).order(ByteOrder.LITTLE_ENDIAN).put(cb).apply { flip() }
      } else {
        ByteBuffer.wrap(cb).order(ByteOrder.LITTLE_ENDIAN)
      }
      val strBuf = if (direct) {
        ByteBuffer.allocateDirect(sb.size).order(ByteOrder.LITTLE_ENDIAN).put(sb).apply { flip() }
      } else {
        ByteBuffer.wrap(sb)
      }
      return cmdBuf to strBuf
    }
  }

  private class RecordingSink : MasonBatchExecutor.BatchSink {
    val log = ArrayList<String>()
    var lastStyleBytes: ByteArray = ByteArray(0)

    override fun onCreateNode(nodeId: Int, kind: Int, subkind: Int, nodeFlags: Int) {
      log.add("create:$nodeId:$kind:$subkind:$nodeFlags")
    }
    override fun onDestroyNode(nodeId: Int) {
      log.add("destroy:$nodeId")
    }
    override fun onInsertChild(parentId: Int, childId: Int, index: Int) {
      log.add("insert:$parentId:$childId:$index")
    }
    override fun onRemoveChild(parentId: Int, childId: Int) {
      log.add("remove:$parentId:$childId")
    }
    override fun onWriteStyleBytes(nodeId: Int, styleOffset: Int, src: ByteBuffer, srcOffset: Int, byteLen: Int) {
      val copy = ByteArray(byteLen) { i -> src.get(srcOffset + i) }
      lastStyleBytes = copy
      log.add("styleBytes:$nodeId:$styleOffset:$byteLen")
    }
    override fun onCommitStyle(nodeId: Int, lowLo: Int, lowHi: Int, highLo: Int, highHi: Int) {
      log.add("commit:$nodeId:$lowLo:$lowHi:$highLo:$highHi")
    }
    override fun onApplyCssDecls(nodeId: Int, css: String) {
      log.add("css:$nodeId:$css")
    }
    override fun onSetText(nodeId: Int, text: String) {
      log.add("text:$nodeId:$text")
    }
    override fun onSetImageSrc(nodeId: Int, src: String) {
      log.add("img:$nodeId:$src")
    }
    override fun onSetScrollOptions(nodeId: Int, scrollFlags: Int, scrollX: Float, scrollY: Float, applyScrollTo: Boolean) {
      log.add("scroll:$nodeId:$scrollFlags:$scrollX:$scrollY:$applyScrollTo")
    }
    override fun onSetInputProp(nodeId: Int, propId: Int, intVal: Int, strVal: String) {
      log.add("input:$nodeId:$propId:$intVal:$strVal")
    }
    override fun onSetEventMask(nodeId: Int, eventMask: Int) {
      log.add("events:$nodeId:$eventMask")
    }
    override fun onLayoutRoot(nodeId: Int, availWidth: Float, availHeight: Float, dpiScale: Float) {
      log.add("layout:$nodeId:$availWidth:$availHeight:$dpiScale")
    }
    override fun onSetPseudoState(nodeId: Int, pseudoMask: Int) {
      log.add("pseudo:$nodeId:$pseudoMask")
    }
    override fun onSetAria(nodeId: Int, propId: Int, value: String) {
      log.add("aria:$nodeId:$propId:$value")
    }
  }

  @Test
  fun decodesAllFifteenOpcodesHeapAndDirect() {
    for (direct in listOf(false, true)) {
      val writer = BatchWriter()
      writer.createNode(1, MasonBatchExecutor.KIND_VIEW, 0, 0)
      writer.createNode(2, MasonBatchExecutor.KIND_TEXT, 2, MasonBatchExecutor.NODE_FLAG_ANONYMOUS)
      writer.insertChild(1, 2, -1)
      writer.writeStyleBytes(1, 106, byteArrayOf(1, 2, 3, 4, 5)) // 5B -> padded to 8B
      writer.commitStyle(1, 0x11, 0x22, 0x33, 0x44)
      writer.applyCssDecls(1, "display:flex;padding:8px")
      writer.setText(2, "Hello 世界 🚀")
      writer.setImageSrc(3, "~/assets/logo.png")
      writer.setScrollOptions(4, MasonBatchExecutor.SCROLL_FLAG_Y or MasonBatchExecutor.SCROLL_FLAG_SHOW_INDICATOR, 10f, 25.5f, true)
      writer.setInputProp(5, MasonBatchExecutor.INPUT_PROP_PLACEHOLDER, 0, "Enter name")
      writer.setEventMask(1, MasonBatchExecutor.EVENT_TAP or MasonBatchExecutor.EVENT_SCROLL)
      writer.layoutRoot(1, 360f, -1f, 3f)
      writer.setPseudoState(2, PseudoState.HOVER.mask or PseudoState.FOCUS.mask)
      writer.setAria(1, MasonBatchExecutor.ARIA_LABEL, "Main card")
      writer.removeChild(1, 2)
      writer.destroyNode(2)

      val (cmdBuf, strBuf) = writer.build(direct = direct)
      val executor = MasonBatchExecutor()
      val sink = RecordingSink()
      val count = executor.decodeBatch(cmdBuf, cmdBuf.limit(), strBuf, strBuf.limit(), sink)

      assertEquals("direct=$direct", 16, count)
      assertEquals(16, sink.log.size)
      assertEquals("create:1:0:0:0", sink.log[0])
      assertEquals("create:2:1:2:1", sink.log[1])
      assertEquals("insert:1:2:-1", sink.log[2])
      assertEquals("styleBytes:1:106:5", sink.log[3])
      assertArrayEquals(byteArrayOf(1, 2, 3, 4, 5), sink.lastStyleBytes)
      assertEquals("commit:1:${0x11}:${0x22}:${0x33}:${0x44}", sink.log[4])
      assertEquals("css:1:display:flex;padding:8px", sink.log[5])
      assertEquals("text:2:Hello 世界 🚀", sink.log[6])
      assertEquals("img:3:~/assets/logo.png", sink.log[7])
      assertEquals("scroll:4:6:10.0:25.5:true", sink.log[8])
      assertEquals("input:5:2:0:Enter name", sink.log[9])
      assertEquals("events:1:${MasonBatchExecutor.EVENT_TAP or MasonBatchExecutor.EVENT_SCROLL}", sink.log[10])
      assertEquals("layout:1:360.0:-1.0:3.0", sink.log[11])
      assertEquals("pseudo:2:${PseudoState.HOVER.mask or PseudoState.FOCUS.mask}", sink.log[12])
      assertEquals("aria:1:1:Main card", sink.log[13])
      assertEquals("remove:1:2", sink.log[14])
      assertEquals("destroy:2", sink.log[15])
      // Caller buffer positions remain untouched.
      assertEquals(0, cmdBuf.position())
      assertEquals(0, strBuf.position())
    }
  }

  @Test
  fun handlesBigEndianByteBufferWithoutMutatingOrder() {
    val writer = BatchWriter()
    writer.createNode(7, MasonBatchExecutor.KIND_BUTTON)
    val (leBuf, strBuf) = writer.build()
    val beBuf = leBuf.duplicate().order(ByteOrder.BIG_ENDIAN)

    val sink = RecordingSink()
    val count = MasonBatchExecutor().decodeBatch(beBuf, beBuf.limit(), strBuf, strBuf.limit(), sink)
    assertEquals(1, count)
    assertEquals("create:7:5:0:0", sink.log[0])
    assertEquals(ByteOrder.BIG_ENDIAN, beBuf.order())
  }

  @Test
  fun emptyValidBatchReturnsZero() {
    val writer = BatchWriter()
    val (cmdBuf, strBuf) = writer.build()
    val sink = RecordingSink()
    assertEquals(0, MasonBatchExecutor().decodeBatch(cmdBuf, cmdBuf.limit(), strBuf, strBuf.limit(), sink))
    assertTrue(sink.log.isEmpty())
  }

  @Test
  fun rejectsInvalidHeaderVersionAlignmentTruncationOpcodeAndBounds() {
    val executor = MasonBatchExecutor()
    val sink = RecordingSink()

    // Too small
    val tiny = ByteBuffer.wrap(ByteArray(4))
    assertEquals(MasonBatchExecutor.ERR_INVALID_HEADER, executor.decodeBatch(tiny, 4, null, 0, sink))

    // Bad magic
    val badMagic = BatchWriter().apply { resetWithHeader(0x12345678, MasonBatchExecutor.VERSION) }.build().first
    assertEquals(MasonBatchExecutor.ERR_INVALID_HEADER, executor.decodeBatch(badMagic, badMagic.limit(), null, 0, sink))

    // Bad version
    val badVer = BatchWriter().apply { resetWithHeader(MasonBatchExecutor.MAGIC, 99) }.build().first
    assertEquals(MasonBatchExecutor.ERR_UNSUPPORTED_VERSION, executor.decodeBatch(badVer, badVer.limit(), null, 0, sink))

    // Unaligned length
    val unaligned = BatchWriter().apply { appendRawByte(1) }.build().first
    assertEquals(MasonBatchExecutor.ERR_UNALIGNED, executor.decodeBatch(unaligned, unaligned.limit(), null, 0, sink))

    // Truncated record payload (OP_CREATE_NODE missing 4B payload -> only 8B record header)
    val truncated = BatchWriter().apply {
      recordHeader(MasonBatchExecutor.OP_CREATE_NODE, 1)
    }.build().first
    assertEquals(MasonBatchExecutor.ERR_TRUNCATED, executor.decodeBatch(truncated, truncated.limit(), null, 0, sink))

    // Unknown opcode
    val unknown = BatchWriter().apply {
      recordHeader(0x7F, 1)
    }.build().first
    assertEquals(MasonBatchExecutor.ERR_UNKNOWN_OPCODE, executor.decodeBatch(unknown, unknown.limit(), null, 0, sink))

    // Out-of-bounds string slice
    val badStr = BatchWriter().apply { setText(1, "hello") }.build().first
    assertEquals(MasonBatchExecutor.ERR_INVALID_STRING, executor.decodeBatch(badStr, badStr.limit(), null, 0, sink))

    // Out-of-bounds style offset (> 920B)
    val badStyle = BatchWriter().apply { writeStyleBytes(1, StyleKeys.STYLE_BUFFER_SIZE - 2, byteArrayOf(1, 2, 3, 4)) }.build().first
    assertEquals(MasonBatchExecutor.ERR_INVALID_STYLE_RANGE, executor.decodeBatch(badStyle, badStyle.limit(), null, 0, sink))
  }

  @Test
  fun denseNodeTableAutoGrowsAndClearsCleanly() {
    val executor = MasonBatchExecutor(initialCapacity = 16)
    assertEquals(16, executor.tableCapacity())
    assertNull(executor.getView(0))
    assertNull(executor.getView(-1))
    assertNull(executor.getView(500))

    val v0 = android.view.View(null)
    val v200 = android.view.View(null)
    executor.registerForeignView(0, v0)
    executor.registerForeignView(200, v200)

    assertTrue(executor.tableCapacity() > 200)
    assertEquals(2, executor.activeNodeCount())
    assertSame(v0, executor.getView(0))
    assertSame(v200, executor.getView(200))
    assertEquals(0, executor.currentEventMask(200))

    val rect = FloatArray(4)
    assertTrue(executor.getRect(200, rect))
    assertFalse(executor.getRect(199, rect))
    assertFalse(executor.getRect(200, FloatArray(3)))

    executor.clear()
    assertEquals(0, executor.activeNodeCount())
    assertNull(executor.getView(0))
    assertNull(executor.getView(200))
  }
}
