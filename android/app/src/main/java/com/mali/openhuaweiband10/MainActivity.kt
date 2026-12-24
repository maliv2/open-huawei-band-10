package com.mali.openhuaweiband10

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.mali.openhuaweiband10.health.Metric
import com.mali.openhuaweiband10.storage.label
import com.mali.openhuaweiband10.ui.theme.IosRed
import com.mali.openhuaweiband10.ui.components.FloatingTabBar
import com.mali.openhuaweiband10.ui.screens.ArchiveScreen
import com.mali.openhuaweiband10.ui.screens.BandScreen
import com.mali.openhuaweiband10.ui.screens.BandSubRoute
import com.mali.openhuaweiband10.ui.screens.HealthScreen
import com.mali.openhuaweiband10.ui.screens.TodayScreen
import com.mali.openhuaweiband10.ui.screens.WorkoutsScreen
import com.mali.openhuaweiband10.ui.theme.OpenBandTheme

class MainActivity : ComponentActivity() {
    private val app by lazy { application as OpenBandApp }
    private var onLocationGranted: (() -> Unit)? = null
    private var onCameraGranted: (() -> Unit)? = null

    private val permissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()
    ) { results ->
        app.recorder.refreshAccess()
        val locOk = results[Manifest.permission.ACCESS_FINE_LOCATION] == true ||
            results[Manifest.permission.ACCESS_COARSE_LOCATION] == true ||
            results[Manifest.permission.ACCESS_BACKGROUND_LOCATION] == true
        if (locOk) {
            onLocationGranted?.invoke()
            onLocationGranted = null
        } else if (results.containsKey(Manifest.permission.ACCESS_FINE_LOCATION) ||
            results.containsKey(Manifest.permission.ACCESS_COARSE_LOCATION)
        ) {
            onLocationGranted = null
        }
        if (results[Manifest.permission.CAMERA] == true) {
            onCameraGranted?.invoke()
            onCameraGranted = null
        } else if (results.containsKey(Manifest.permission.CAMERA)) {
            onCameraGranted = null
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            OpenBandRoot(
                app = app,
                onRequestBle = { requestBlePermissions() },
                onRequestLocation = { onGranted -> requestLocationPermissions(onGranted) },
                onRequestBackgroundLocation = { requestBackgroundLocationPermission() },
                onRequestCamera = { onGranted -> requestCameraPermission(onGranted) },
            )
        }
    }

    override fun onResume() {
        super.onResume()
        app.recorder.refreshAccess()
        app.pcSession.resume()
        app.band.resumeSavedBand()
        app.band.checkSchedule()
    }

    private fun requestBlePermissions() {
        val perms = buildList {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                add(Manifest.permission.BLUETOOTH_SCAN)
                add(Manifest.permission.BLUETOOTH_CONNECT)
            } else {
                add(Manifest.permission.ACCESS_FINE_LOCATION)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                add(Manifest.permission.POST_NOTIFICATIONS)
            }
        }
        permissionLauncher.launch(perms.toTypedArray())
    }

    private fun requestLocationPermissions(onGranted: (() -> Unit)? = null) {
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED) {
            app.recorder.refreshAccess()
            onGranted?.invoke()
            return
        }
        onLocationGranted = onGranted
        permissionLauncher.launch(
            arrayOf(
                Manifest.permission.ACCESS_FINE_LOCATION,
                Manifest.permission.ACCESS_COARSE_LOCATION,
            )
        )
    }

    private fun requestBackgroundLocationPermission() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            permissionLauncher.launch(arrayOf(Manifest.permission.ACCESS_BACKGROUND_LOCATION))
        } else {
            requestLocationPermissions()
        }
    }

    private fun requestCameraPermission(onGranted: (() -> Unit)? = null) {
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            onGranted?.invoke()
            return
        }
        onCameraGranted = onGranted
        permissionLauncher.launch(arrayOf(Manifest.permission.CAMERA))
    }
}

@Composable
private fun OpenBandRoot(
    app: OpenBandApp,
    onRequestBle: () -> Unit,
    onRequestLocation: ((() -> Unit)?) -> Unit,
    onRequestBackgroundLocation: () -> Unit,
    onRequestCamera: ((() -> Unit)?) -> Unit,
) {
    var language by remember { mutableStateOf(app.store.language) }
    var theme by remember { mutableStateOf(app.store.theme) }
    var selectedTab by remember { mutableIntStateOf(0) }
    var healthInitialMetric by remember { mutableStateOf<Metric?>(null) }
    var healthResetTick by remember { mutableIntStateOf(0) }
    var bandSubRoute by remember { mutableStateOf(BandSubRoute.NONE) }
    val ringing by app.band.ringing.collectAsState()

    LaunchedEffect(Unit) {
        app.pcSession.resume()
        app.band.resumeSavedBand()
    }

    BackHandler(enabled = selectedTab == 3 && bandSubRoute != BandSubRoute.NONE) {
        bandSubRoute = BandSubRoute.NONE
    }

    OpenBandTheme(themeMode = theme) {
        key(language) {
            Surface(
                modifier = Modifier.fillMaxSize(),
                color = MaterialTheme.colorScheme.background,
                contentColor = MaterialTheme.colorScheme.onBackground,
            ) {
            Box(modifier = Modifier.fillMaxSize()) {
                when (selectedTab) {
                    0 -> TodayScreen(
                        band = app.band,
                        recorder = app.recorder,
                        store = app.store,
                        onSelectTab = { tab ->
                            bandSubRoute = BandSubRoute.NONE
                            selectedTab = tab
                        },
                        onOpenMetricDetail = { metric ->
                            healthInitialMetric = metric
                            selectedTab = 1
                        },
                        onOpenProfile = {
                            bandSubRoute = BandSubRoute.PROFILE
                            selectedTab = 3
                        },
                        onLanguageChanged = { language = it },
                        onThemeChanged = { theme = it },
                        onRequestLocationPermission = { onRequestLocation(null) },
                        onRequestBackgroundLocationPermission = onRequestBackgroundLocation,
                    )
                    1 -> HealthScreen(
                        band = app.band,
                        initialMetric = healthInitialMetric,
                        resetTick = healthResetTick,
                    )
                    2 -> WorkoutsScreen(
                        band = app.band,
                        recorder = app.recorder,
                    )
                    3 -> BandScreen(
                        band = app.band,
                        pc = app.pcSession,
                        recorder = app.recorder,
                        subRoute = bandSubRoute,
                        onNavigate = { bandSubRoute = it },
                        onRequestBlePermissions = onRequestBle,
                        onRequestLocationPermission = onRequestLocation,
                        onRequestCameraPermission = onRequestCamera,
                    )
                    4 -> ArchiveScreen(
                        archive = app.archive,
                        store = app.store,
                    )
                }

                if (ringing) {
                    Surface(
                        color = IosRed,
                        shape = RoundedCornerShape(16.dp),
                        modifier = Modifier
                            .align(Alignment.TopCenter)
                            .statusBarsPadding()
                            .padding(horizontal = 16.dp, vertical = 8.dp)
                            .fillMaxWidth(),
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                label("Band is ringing your phone", "Bileklik telefonunu çaldırıyor"),
                                color = Color.White,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier.weight(1f),
                            )
                            Button(
                                onClick = { app.band.phoneAlert(false, notifyBand = true) },
                                colors = ButtonDefaults.buttonColors(containerColor = Color.White, contentColor = IosRed),
                            ) {
                                Text(label("Silence", "Sustur"), fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }

                FloatingTabBar(
                    selectedTab = selectedTab,
                    onSelect = { tab ->
                        if (tab != 1) healthInitialMetric = null
                        if (tab == 1 && selectedTab == 1) {
                            healthInitialMetric = null
                            healthResetTick += 1
                        }
                        if (tab == 3 && selectedTab == 3) bandSubRoute = BandSubRoute.NONE
                        selectedTab = tab
                    },
                    modifier = Modifier.align(Alignment.BottomCenter),
                )
            }
            }
        }
    }
}
