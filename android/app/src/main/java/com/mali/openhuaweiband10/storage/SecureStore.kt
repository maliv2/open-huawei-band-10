package com.mali.openhuaweiband10.storage

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import com.mali.openhuaweiband10.companion.PCPair
import com.mali.openhuaweiband10.protocol.BandIdentity
import com.mali.openhuaweiband10.protocol.BandProfile
import com.mali.openhuaweiband10.protocol.BandSnapshot
import com.mali.openhuaweiband10.protocol.Zones
import com.mali.openhuaweiband10.weather.City
import com.mali.openhuaweiband10.weather.SavedWeather
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

class SecureStore(context: Context) {
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    val prefs: SharedPreferences = context.getSharedPreferences("open_band_prefs", Context.MODE_PRIVATE)

    private val secure: SharedPreferences = runCatching {
        val masterKey = MasterKey.Builder(context)
            .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
            .build()
        EncryptedSharedPreferences.create(
            context,
            "open_band_secure",
            masterKey,
            EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
            EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
        )
    }.getOrElse {
        context.getSharedPreferences("open_band_secure_fallback", Context.MODE_PRIVATE)
    }

    var language: String
        get() = prefs.getString("language", "system") ?: "system"
        set(value) {
            prefs.edit().putString("language", value).apply()
            AppStrings.languageChoice = value
        }

    var theme: String
        get() = prefs.getString("theme", "system") ?: "system"
        set(value) = prefs.edit().putString("theme", value).apply()

    var stepGoal: Int
        get() = prefs.getInt("goal", 10_000)
        set(value) = prefs.edit().putInt("goal", value.coerceIn(500, 50_000)).apply()

    var automaticBand: Boolean
        get() = prefs.getBoolean("automaticBand", true)
        set(value) = prefs.edit().putBoolean("automaticBand", value).apply()

    var savedBandAddress: String?
        get() = prefs.getString("band", null)
        set(value) = prefs.edit().putString("band", value).apply()

    var weatherReportsEnabled: Boolean
        get() = !prefs.getBoolean("weatherReportsOff", false)
        set(value) = prefs.edit().putBoolean("weatherReportsOff", !value).apply()

    var fixedWeather: Boolean
        get() = prefs.getBoolean("fixedWeather", false)
        set(value) = prefs.edit().putBoolean("fixedWeather", value).apply()

    var forwardNotifications: Boolean
        get() = prefs.getBoolean("forwardNotifications", true)
        set(value) = prefs.edit().putBoolean("forwardNotifications", value).apply()

    var excludedNotificationApps: String
        get() = prefs.getString("excludedNotificationApps", "") ?: ""
        set(value) = prefs.edit().putString("excludedNotificationApps", value).apply()

    // HiChain identity per band MAC address
    fun readIdentity(address: String): BandIdentity? {
        val raw = secure.getString("hichain.$address", null) ?: return null
        return runCatching { json.decodeFromString<BandIdentity>(raw) }.getOrNull()?.takeIf { it.valid }
    }

    fun saveIdentity(address: String, identity: BandIdentity) {
        secure.edit().putString("hichain.$address", json.encodeToString(identity)).apply()
    }

    // Profile
    fun saveProfile(profile: BandProfile, bandId: String? = null) {
        val raw = json.encodeToString(profile)
        secure.edit().apply {
            putString("profile.default", raw)
            if (bandId != null) putString("profile.$bandId", raw)
        }.apply()
    }

    fun loadProfile(bandId: String? = null): BandProfile? {
        val keys = listOfNotNull(
            bandId?.let { "profile.$it" },
            "profile.default",
            savedBandAddress?.takeIf { it != bandId }?.let { "profile.$it" },
        )
        for (k in keys) {
            val raw = secure.getString(k, null) ?: continue
            val parsed = runCatching { json.decodeFromString<BandProfile>(raw) }.getOrNull()
            if (parsed != null) return parsed
        }
        return null
    }

    // Band Snapshot backup
    fun saveSnapshot(bandId: String, snapshot: BandSnapshot) {
        secure.edit().putString("band.$bandId", json.encodeToString(snapshot)).apply()
    }

    fun readSnapshot(bandId: String): BandSnapshot? {
        val raw = secure.getString("band.$bandId", null) ?: return null
        return runCatching { json.decodeFromString<BandSnapshot>(raw) }.getOrNull()
    }

    // Linux PC pairing
    fun savePCPair(pair: PCPair) {
        secure.edit().putString("linux-pair-v1", json.encodeToString(pair)).apply()
    }

    fun readPCPair(): PCPair? {
        val raw = secure.getString("linux-pair-v1", null) ?: return null
        return runCatching { json.decodeFromString<PCPair>(raw) }.getOrNull()
    }

    fun deletePCPair() {
        secure.edit().remove("linux-pair-v1").apply()
    }

    // Per-band preferences
    fun getSetting(bandId: String, settingId: String): Boolean? =
        if (prefs.contains("setting.$bandId.$settingId")) prefs.getBoolean("setting.$bandId.$settingId", false) else null

    fun setSetting(bandId: String, settingId: String, value: Boolean) {
        prefs.edit().putBoolean("setting.$bandId.$settingId", value).apply()
    }

    fun getAlert(bandId: String, cmd: Int): Int? =
        if (prefs.contains("alert.$bandId.$cmd")) prefs.getInt("alert.$bandId.$cmd", 0) else null

    fun setAlert(bandId: String, cmd: Int, value: Int) {
        prefs.edit().putInt("alert.$bandId.$cmd", value).apply()
    }

    fun getBandGoal(bandId: String): Int? =
        if (prefs.contains("goal.$bandId")) prefs.getInt("goal.$bandId", 10_000) else null

    fun setBandGoal(bandId: String, goal: Int) {
        prefs.edit().putInt("goal.$bandId", goal).apply()
    }

    fun isProfileSent(bandId: String): Boolean = prefs.getBoolean("profileSent.$bandId", false)
    fun setProfileSent(bandId: String, sent: Boolean) {
        if (sent) prefs.edit().putBoolean("profileSent.$bandId", true).apply()
        else prefs.edit().remove("profileSent.$bandId").apply()
    }

    fun isOfflineConfirmed(client: String): Boolean = prefs.getBoolean("offline.$client", false)
    fun setOfflineConfirmed(client: String, confirmed: Boolean) {
        if (confirmed) prefs.edit().putBoolean("offline.$client", true).apply()
        else prefs.edit().remove("offline.$client").apply()
    }

    fun getLeftWrist(bandId: String): Boolean? =
        if (prefs.contains("leftWrist.$bandId")) prefs.getBoolean("leftWrist.$bandId", true) else null

    fun setLeftWrist(bandId: String, left: Boolean) {
        prefs.edit().putBoolean("leftWrist.$bandId", left).apply()
    }

    fun hasPendingStop(bandId: String): Boolean = prefs.getBoolean("stopAlert.$bandId", false)
    fun setPendingStop(bandId: String, pending: Boolean) {
        if (pending) prefs.edit().putBoolean("stopAlert.$bandId", true).apply()
        else prefs.edit().remove("stopAlert.$bandId").apply()
    }

    // Zones
    fun isZonesCustom(bandId: String?): Boolean =
        bandId != null && prefs.getBoolean("zonesCustom.$bandId", false)

    fun setZonesCustom(bandId: String, custom: Boolean) {
        prefs.edit().putBoolean("zonesCustom.$bandId", custom).apply()
    }

    fun savedZones(bandId: String?): Zones? {
        if (bandId == null) return null
        val raw = prefs.getString("zones.$bandId", null) ?: return null
        return runCatching { json.decodeFromString<Zones>(raw) }.getOrNull()?.takeIf { it.valid }
    }

    fun saveZones(bandId: String, zones: Zones) {
        prefs.edit().putString("zones.$bandId", json.encodeToString(zones)).apply()
    }

    fun effectiveZones(bandId: String?): Zones {
        if (isZonesCustom(bandId)) savedZones(bandId)?.let { return it }
        loadProfile(bandId)?.age()?.takeIf { it in 5..120 }?.let { return Zones.forAge(it) }
        return Zones()
    }

    // Weather cache
    fun saveWeather(weather: SavedWeather, fixed: Boolean) {
        prefs.edit().putString(if (fixed) "weather" else "nearbyWeather", json.encodeToString(weather)).apply()
    }

    fun currentWeather(): SavedWeather? {
        val raw = prefs.getString(if (fixedWeather) "weather" else "nearbyWeather", null) ?: return null
        return runCatching { json.decodeFromString<SavedWeather>(raw) }.getOrNull()?.takeIf { it.forecast.valid }
    }

    fun saveChosenCity(city: City) {
        prefs.edit().putString("chosenWeatherCity", json.encodeToString(city)).apply()
    }

    fun chosenCity(): City? {
        val raw = prefs.getString("chosenWeatherCity", null)
        if (raw != null) {
            runCatching { json.decodeFromString<City>(raw) }.getOrNull()?.let { return it }
        }
        val weatherRaw = prefs.getString("weather", null) ?: return null
        return runCatching { json.decodeFromString<SavedWeather>(weatherRaw) }.getOrNull()?.city
    }

    // Route offsets
    fun getWorkoutStarts(): List<Int> =
        prefs.getString("workoutStarts", null)?.split(",")?.mapNotNull { it.toIntOrNull() } ?: emptyList()

    fun setWorkoutStarts(starts: List<Int>) {
        prefs.edit().putString("workoutStarts", starts.joinToString(",")).apply()
    }

    fun getRouteBreaks(): List<Int> =
        prefs.getString("routeBreaks", null)?.split(",")?.mapNotNull { it.toIntOrNull() } ?: emptyList()

    fun setRouteBreaks(breaks: List<Int>) {
        prefs.edit().putString("routeBreaks", breaks.joinToString(",")).apply()
    }
}
