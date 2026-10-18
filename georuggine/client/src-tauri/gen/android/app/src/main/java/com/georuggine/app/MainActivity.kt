
package com.georuggine.app

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {

    companion object {
        private const val LOCAL_NETWORK_PERMISSION_REQUEST = 1001
        private const val ANDROID_17_API_LEVEL = 37
        private const val LOCAL_NETWORK_PERMISSION =
            "android.permission.ACCESS_LOCAL_NETWORK"
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        requestLocalNetworkPermissionIfNeeded()
    }

    private fun requestLocalNetworkPermissionIfNeeded() {

        // Android 17 introduce il permesso runtime
        // per accedere direttamente alla rete locale.
        if (Build.VERSION.SDK_INT < ANDROID_17_API_LEVEL) {
            return
        }

        // Se il permesso è già stato concesso,
        // non mostriamo nuovamente la richiesta.
        if (
            checkSelfPermission(LOCAL_NETWORK_PERMISSION) ==
            PackageManager.PERMISSION_GRANTED
        ) {
            return
        }

        // Mostra la finestra di autorizzazione Android.
        requestPermissions(
            arrayOf(LOCAL_NETWORK_PERMISSION),
            LOCAL_NETWORK_PERMISSION_REQUEST
        )
    }
}
