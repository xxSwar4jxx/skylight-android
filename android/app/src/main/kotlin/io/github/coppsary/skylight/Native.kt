package io.github.coppsary.skylight

import android.graphics.Bitmap

/** The island itself, written in Rust. See crates/skylight/src/android/bridge.rs. */
object Native {
    init {
        System.loadLibrary("skylight")
    }

    /**
     * Starts it on a thread of its own, once for each process. It calls back into [host].
     * False if this process already ran it and cannot start it again.
     */
    @JvmStatic external fun start(host: Class<*>, files: String, cache: String, locale: String): Boolean

    /** [pane] is 0 for the island and 1 for the settings; places are in pixels of its picture. */
    @JvmStatic external fun touch(pane: Int, what: Int, x: Float, y: Float)

    /** What was written. A letter taken back is \b. */
    @JvmStatic external fun type(pane: Int, typed: String)

    /**
     * The hole is the camera in the middle of the top edge, all 0 without one there.
     * [narrow] is the least width of this device in dp, and [zoom] what the user wants.
     */
    @JvmStatic external fun display(
        width: Int, height: Int, density: Float, status: Int,
        holeWidth: Int, holeMiddle: Int, holeEnd: Int, over: Boolean, rate: Float,
        narrow: Float, zoom: Float,
    )

    @JvmStatic external fun tell(kind: String, what: String)

    /**
     * Copies the last picture. False if the bitmap has another size than it. Writes into [place]
     * which part of the canvas it is, as left, top, right and bottom, and the size of the canvas.
     */
    @JvmStatic external fun draw(pane: Int, bitmap: Bitmap, place: IntArray): Boolean
}
