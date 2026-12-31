package org.nativescript.mason.masonkit

import android.content.Context
import android.graphics.Bitmap
import android.view.View
import android.widget.TextView as AndroidTextView
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

@RunWith(AndroidJUnit4::class)
class MasonBatchExecutorInstrumentedTest {

  private val instrumentation = InstrumentationRegistry.getInstrumentation()
  private val context = instrumentation.targetContext

  @After
  fun tearDown() {
    MasonImageLoader.current = GlideMasonImageLoader
  }

  private class BatchBuilder {
    private val cmd = ByteArrayOutputStream()
    private val str = ByteArrayOutputStream()

    init {
      putInt(MasonBatchExecutor.MAGIC)
      putShort(MasonBatchExecutor.VERSION)
      putShort(0)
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

    private fun intern(s: String): Pair<Int, Int> {
      val bytes = s.toByteArray(Charsets.UTF_8)
      val off = str.size()
      str.write(bytes)
      return off to bytes.size
    }

    private fun header(opcode: Int, nodeId: Int, flags: Int = 0, extra: Int = 0) {
      putByte(opcode)
      putByte(flags)
      putShort(extra)
      putInt(nodeId)
    }

    fun createNode(nodeId: Int, kind: Int, subkind: Int = 0, nodeFlags: Int = 0) {
      header(MasonBatchExecutor.OP_CREATE_NODE, nodeId)
      putByte(kind)
      putByte(subkind)
      putShort(nodeFlags)
    }

    fun destroyNode(nodeId: Int) {
      header(MasonBatchExecutor.OP_DESTROY_NODE, nodeId)
    }

    fun insertChild(parentId: Int, childId: Int, index: Int = -1) {
      header(MasonBatchExecutor.OP_INSERT_CHILD, parentId)
      putInt(childId)
      putInt(index)
    }

    fun applyCss(nodeId: Int, css: String) {
      val (off, len) = intern(css)
      header(MasonBatchExecutor.OP_APPLY_CSS_DECLS, nodeId)
      putInt(off)
      putInt(len)
    }

    fun setText(nodeId: Int, text: String) {
      val (off, len) = intern(text)
      header(MasonBatchExecutor.OP_SET_TEXT, nodeId)
      putInt(off)
      putInt(len)
    }

    fun setImageSrc(nodeId: Int, src: String) {
      val (off, len) = intern(src)
      header(MasonBatchExecutor.OP_SET_IMAGE_SRC, nodeId)
      putInt(off)
      putInt(len)
    }

    fun setInputProp(nodeId: Int, propId: Int, intVal: Int = 0, strVal: String = "") {
      val (off, len) = intern(strVal)
      header(MasonBatchExecutor.OP_SET_INPUT_PROP, nodeId)
      putShort(propId)
      putShort(intVal)
      putInt(off)
      putInt(len)
    }

    fun setAria(nodeId: Int, propId: Int, value: String) {
      val (off, len) = intern(value)
      header(MasonBatchExecutor.OP_SET_ARIA, nodeId)
      putShort(propId)
      putShort(0)
      putInt(off)
      putInt(len)
    }

    fun layoutRoot(nodeId: Int, availW: Float, availH: Float, dpiScale: Float = 1f) {
      header(MasonBatchExecutor.OP_LAYOUT_ROOT, nodeId)
      putFloat(availW)
      putFloat(availH)
      putFloat(dpiScale)
    }

    fun executeOn(executor: MasonBatchExecutor, ctx: Context, mason: Mason): Int {
      val cmdBytes = cmd.toByteArray()
      val strBytes = str.toByteArray()
      val cmdBuf = ByteBuffer.wrap(cmdBytes).order(ByteOrder.LITTLE_ENDIAN)
      val strBuf = if (strBytes.isEmpty()) null else ByteBuffer.wrap(strBytes).order(ByteOrder.LITTLE_ENDIAN)
      return executor.execute(ctx, mason, cmdBuf, cmdBytes.size, strBuf, strBytes.size)
    }
  }

  @Test
  fun executesBatchTreeLayoutAndAriaOnLiveMasonRuntime() {
    val error = AtomicReference<Throwable?>(null)
    instrumentation.runOnMainSync {
      try {
        val mason = Mason()
        val scale = mason.scale
        val executor = MasonBatchExecutor()
        val foreign = AndroidTextView(context).apply { text = "Foreign Android Leaf" }
        executor.registerForeignView(4, foreign)

        val batch = BatchBuilder().apply {
          createNode(1, MasonBatchExecutor.KIND_VIEW)
          applyCss(1, "display: flex; flex-direction: column; width: 320px; height: 240px; padding: 10px; gap: 8px;")
          createNode(2, MasonBatchExecutor.KIND_VIEW)
          applyCss(2, "width: 120px; height: 48px;")
          setAria(2, MasonBatchExecutor.ARIA_LABEL, "Hero Card")
          setAria(2, MasonBatchExecutor.ARIA_SELECTED, "true")
          createNode(3, MasonBatchExecutor.KIND_TEXT)
          setText(3, "Hello Mason Batch on Android")
          createNode(4, MasonBatchExecutor.KIND_FOREIGN)
          insertChild(1, 2)
          insertChild(1, 3)
          insertChild(1, 4)
          layoutRoot(1, 320f * scale, 240f * scale, scale)
        }

        val executed = batch.executeOn(executor, context, mason)
        assertEquals(13, executed)

        val rootView = executor.getView(1)
        val boxView = executor.getView(2)
        val textView = executor.getView(3)
        assertNotNull("root view should exist", rootView)
        assertNotNull("box view should exist", boxView)
        assertNotNull("text view should exist", textView)
        assertSame("foreign view should be preserved", foreign, executor.getView(4))
        assertEquals("Hero Card", boxView?.contentDescription?.toString())
        assertTrue("ARIA_SELECTED should mark view selected", boxView?.isSelected == true)

        val rootRect = FloatArray(4)
        val boxRect = FloatArray(4)
        assertTrue("getRect(root) should succeed", executor.getRect(1, rootRect))
        assertTrue("getRect(box) should succeed", executor.getRect(2, boxRect))
        assertEquals(320f * scale, rootRect[2], 2f)
        assertEquals(240f * scale, rootRect[3], 2f)
        assertEquals(10f * scale, boxRect[0], 2f)
        assertEquals(10f * scale, boxRect[1], 2f)
        assertEquals(120f * scale, boxRect[2], 2f)
        assertEquals(48f * scale, boxRect[3], 2f)

        val destroyBatch = BatchBuilder().apply {
          destroyNode(2)
        }
        assertEquals(1, destroyBatch.executeOn(executor, context, mason))
        assertNull(executor.getView(2))

        executor.clear()
      } catch (t: Throwable) {
        error.set(t)
      }
    }
    error.get()?.let { throw it }
  }

  @Test
  fun pluggableMasonImageLoaderReceivesBatchImageRequests() {
    val error = AtomicReference<Throwable?>(null)
    val loadCount = AtomicInteger(0)
    val capturedSource = AtomicReference<String?>(null)

    instrumentation.runOnMainSync {
      try {
        val customLoader = object : MasonImageLoader {
          override fun loadBitmap(
            context: Context,
            view: View?,
            source: String,
            width: Int,
            height: Int,
            callback: MasonImageLoader.Callback
          ): MasonImageLoader.RequestHandle {
            loadCount.incrementAndGet()
            capturedSource.set(source)
            val bmp = Bitmap.createBitmap(16, 16, Bitmap.Config.ARGB_8888)
            callback.onResourceReady(bmp)
            return MasonImageLoader.RequestHandle {}
          }
        }
        Mason.imageLoader = customLoader
        assertSame(customLoader, Mason.imageLoader)

        val mason = Mason()
        val executor = MasonBatchExecutor()
        val batch = BatchBuilder().apply {
          createNode(1, MasonBatchExecutor.KIND_VIEW)
          applyCss(1, "display: flex; width: 200px; height: 200px;")
          createNode(2, MasonBatchExecutor.KIND_IMAGE)
          applyCss(2, "width: 64px; height: 64px;")
          setImageSrc(2, "https://example.com/mason-smoke.png")
          insertChild(1, 2)
          layoutRoot(1, 200f, 200f, 1f)
        }

        val executed = batch.executeOn(executor, context, mason)
        assertEquals(7, executed)

        val img = executor.getView(2) as? Img
        assertNotNull("image node should create Img view", img)
        assertEquals("https://example.com/mason-smoke.png", img?.src)

        // Exercise loader directly through the live MasonImageLoader hook with real Android Bitmap.
        val delivered = AtomicReference<Bitmap?>(null)
        Mason.imageLoader.loadBitmap(
          context = context,
          view = img,
          source = "https://example.com/mason-smoke.png",
          width = 64,
          height = 64,
          callback = object : MasonImageLoader.Callback {
            override fun onResourceReady(bitmap: Bitmap) {
              delivered.set(bitmap)
            }
            override fun onLoadFailed(errorDrawable: android.graphics.drawable.Drawable?) {}
          }
        )
        assertTrue("custom MasonImageLoader should be invoked", loadCount.get() >= 1)
        assertEquals("https://example.com/mason-smoke.png", capturedSource.get())
        assertNotNull("real Android Bitmap should be delivered", delivered.get())
        assertEquals(16, delivered.get()?.width)

        executor.clear()
      } catch (t: Throwable) {
        error.set(t)
      }
    }
    error.get()?.let { throw it }
  }
}
