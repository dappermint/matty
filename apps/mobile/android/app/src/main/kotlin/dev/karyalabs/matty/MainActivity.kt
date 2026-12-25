package dev.karyalabs.matty

import android.content.Context
import android.os.Bundle
import io.flutter.embedding.android.FlutterActivity

class MainActivity : FlutterActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        System.loadLibrary("matty_mobile")
        prepareHttps(applicationContext)
        super.onCreate(savedInstanceState)
    }

    /** In crates/matty-mobile/src/android.rs. */
    private external fun prepareHttps(context: Context)
}
