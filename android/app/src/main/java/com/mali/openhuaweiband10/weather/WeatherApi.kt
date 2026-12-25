package com.mali.openhuaweiband10.weather

import android.content.Context
import android.location.Geocoder
import com.mali.openhuaweiband10.protocol.BandError
import com.mali.openhuaweiband10.storage.AppStrings
import com.mali.openhuaweiband10.storage.label
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.util.Locale

object WeatherApi {
    private val json = Json { ignoreUnknownKeys = true }

    @Serializable
    private data class SearchResults(val results: List<City>? = null)

    @Serializable
    private data class AirReport(val current: Forecast.Air)

    private suspend fun getText(host: String, path: String, params: Map<String, String>): String =
        withContext(Dispatchers.IO) {
            val query = params.entries.joinToString("&") { (k, v) ->
                "${URLEncoder.encode(k, "UTF-8")}=${URLEncoder.encode(v, "UTF-8")}"
            }
            val url = URL("https://$host$path?$query")
            val conn = (url.openConnection() as HttpURLConnection).apply {
                connectTimeout = 10_000
                readTimeout = 10_000
                requestMethod = "GET"
            }
            try {
                if (conn.responseCode != 200) throw BandError.Packet()
                conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
            } finally {
                conn.disconnect()
            }
        }

    suspend fun search(name: String): List<City> {
        val text = getText(
            host = "geocoding-api.open-meteo.com",
            path = "/v1/search",
            params = mapOf(
                "name" to name,
                "language" to AppStrings.currentCode(),
                "count" to "8",
            )
        )
        return json.decodeFromString<SearchResults>(text).results ?: emptyList()
    }

    suspend fun marine(city: City): MarineReport {
        val text = getText(
            host = "marine-api.open-meteo.com",
            path = "/v1/marine",
            params = mapOf(
                "latitude" to city.latitude.toString(),
                "longitude" to city.longitude.toString(),
                "hourly" to "sea_level_height_msl",
                "cell_selection" to "sea",
                "timeformat" to "unixtime",
                "timezone" to "auto",
                "past_days" to "1",
                "forecast_days" to "7",
            )
        )
        return json.decodeFromString(text)
    }

    suspend fun fetch(city: City): SavedWeather = coroutineScope {
        val coords = mapOf(
            "latitude" to city.latitude.toString(),
            "longitude" to city.longitude.toString(),
            "timeformat" to "unixtime",
            "timezone" to "auto",
        )
        val weatherParams = coords + mapOf(
            "forecast_days" to "8",
            "current" to "temperature_2m,weather_code,apparent_temperature,relative_humidity_2m,wind_speed_10m,wind_direction_10m",
            "hourly" to "temperature_2m,weather_code,precipitation_probability,uv_index",
            "daily" to "temperature_2m_min,temperature_2m_max,weather_code,sunrise,sunset",
        )
        val airParams = coords + mapOf("current" to "pm2_5,european_aqi")

        val airDeferred = async {
            runCatching {
                val t = getText("air-quality-api.open-meteo.com", "/v1/air-quality", airParams)
                json.decodeFromString<AirReport>(t).current
            }.getOrNull()
        }
        val marineDeferred = async {
            runCatching { marine(city) }.getOrNull()
        }
        val forecastText = getText("api.open-meteo.com", "/v1/forecast", weatherParams)
        val forecast = json.decodeFromString<Forecast>(forecastText)
        if (!forecast.valid) throw BandError.Packet()
        SavedWeather(
            city = city,
            forecast = forecast.copy(air = airDeferred.await()),
            marine = marineDeferred.await(),
        )
    }

    @Suppress("DEPRECATION")
    suspend fun reverseGeocode(context: Context, latitude: Double, longitude: Double, fallback: String?): City =
        withContext(Dispatchers.IO) {
            val base = City.nearby(latitude, longitude)
            val candidates = ArrayList<String?>()
            runCatching {
                if (Geocoder.isPresent()) {
                    val geocoder = Geocoder(context, Locale.getDefault())
                    val list = geocoder.getFromLocation(latitude, longitude, 1)
                    val addr = list?.firstOrNull()
                    if (addr != null) {
                        candidates.add(addr.subAdminArea)
                        candidates.add(addr.locality)
                        candidates.add(addr.subLocality)
                        candidates.add(addr.adminArea)
                    }
                }
            }
            candidates.add(fallback)
            base.named(candidates)
        }
}
