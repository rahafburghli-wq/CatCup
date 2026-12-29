package com.catcup.editor

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.transformer.Composition
import androidx.media3.transformer.ExportResult
import androidx.media3.transformer.ExportException
import androidx.media3.transformer.Transformer
import androidx.media3.ui.PlayerView
import java.io.File
import java.util.Locale

private val Ink = Color(0xFF090B13)
private val Panel = Color(0xFF141827)
private val PanelRaised = Color(0xFF1D2437)
private val Accent = Color(0xFF9B82FF)
private val Mint = Color(0xFF78E3CE)
private val Muted = Color(0xFF9AA4B8)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme(
                colorScheme = darkColorScheme(
                    primary = Accent,
                    secondary = Mint,
                    background = Ink,
                    surface = Panel,
                    onPrimary = Color.White,
                    onBackground = Color.White,
                    onSurface = Color.White
                )
            ) {
                CatCupEditor()
            }
        }
    }
}

@OptIn(UnstableApi::class)
@Composable
private fun CatCupEditor() {
    val context = LocalContext.current
    val player = remember { ExoPlayer.Builder(context).build() }

    var selectedUri by remember { mutableStateOf<Uri?>(null) }
    var clipName by remember { mutableStateOf("No video selected") }
    var durationMs by remember { mutableLongStateOf(0L) }
    var trimStartMs by remember { mutableLongStateOf(0L) }
    var trimEndMs by remember { mutableLongStateOf(0L) }
    var isExporting by remember { mutableStateOf(false) }
    var statusMessage by remember { mutableStateOf("Import a video to start editing.") }

    DisposableEffect(player) {
        val listener = object : Player.Listener {
            override fun onPlaybackStateChanged(playbackState: Int) {
                if (playbackState == Player.STATE_READY) {
                    val playerDuration = player.duration
                    if (playerDuration > 0L && playerDuration != androidx.media3.common.C.TIME_UNSET) {
                        durationMs = playerDuration
                        trimStartMs = 0L
                        trimEndMs = playerDuration
                    }
                }
            }
        }
        player.addListener(listener)
        onDispose {
            player.removeListener(listener)
            player.release()
        }
    }

    val importLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri != null) {
            try {
                context.contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION
                )
            } catch (_: SecurityException) {
                // Some document providers grant only temporary access.
            }
            selectedUri = uri
            clipName = queryDisplayName(context, uri)
            durationMs = 0L
            trimStartMs = 0L
            trimEndMs = 0L
            statusMessage = "Loading video preview..."
            player.setMediaItem(MediaItem.fromUri(uri))
            player.prepare()
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Ink)
            .statusBarsPadding()
            .navigationBarsPadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 18.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(15.dp))
                        .background(Accent),
                    contentAlignment = Alignment.Center
                ) {
                    Text("🐱", fontSize = 24.sp)
                }
                Spacer(Modifier.width(11.dp))
                Column {
                    Text(
                        "CatCup",
                        fontSize = 25.sp,
                        fontWeight = FontWeight.ExtraBold,
                        color = Color.White
                    )
                    Text("VIDEO STUDIO", fontSize = 10.sp, color = Muted, letterSpacing = 2.sp)
                }
            }
            Surface(color = PanelRaised, shape = CircleShape) {
                Text(
                    "EARLY ACCESS",
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                    color = Mint,
                    fontSize = 9.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = 1.sp
                )
            }
        }

        Column(verticalArrangement = Arrangement.spacedBy(9.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Preview", fontSize = 18.sp, fontWeight = FontWeight.Bold)
                Text("16:9 • Original preview", fontSize = 11.sp, color = Muted)
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(16f / 9f)
                    .clip(RoundedCornerShape(22.dp))
                    .background(Color.Black),
                contentAlignment = Alignment.Center
            ) {
                if (selectedUri != null) {
                    AndroidView(
                        modifier = Modifier.fillMaxSize(),
                        factory = { viewContext ->
                            PlayerView(viewContext).apply {
                                player = player
                                useController = true
                                setShowBuffering(PlayerView.SHOW_BUFFERING_WHEN_PLAYING)
                            }
                        },
                        update = { it.player = player }
                    )
                } else {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text("▶", fontSize = 42.sp, color = Accent)
                        Spacer(Modifier.height(8.dp))
                        Text("Your video will appear here", color = Color.White, fontWeight = FontWeight.SemiBold)
                        Text("Import a clip to begin", color = Muted, fontSize = 12.sp)
                    }
                }
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Button(
                onClick = { importLauncher.launch(arrayOf("video/*")) },
                enabled = !isExporting,
                modifier = Modifier.weight(1f),
                colors = ButtonDefaults.buttonColors(containerColor = Accent),
                shape = RoundedCornerShape(14.dp)
            ) {
                Text(if (selectedUri == null) "＋  Import video" else "＋  Replace video", fontWeight = FontWeight.Bold)
            }
            OutlinedButton(
                onClick = { player.seekTo(0L); player.playWhenReady = false },
                enabled = selectedUri != null && !isExporting,
                shape = RoundedCornerShape(14.dp)
            ) {
                Text("↺  Reset")
            }
        }

        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(20.dp),
            color = Panel
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Timeline", fontSize = 18.sp, fontWeight = FontWeight.Bold)
                    Text("ONE CLIP", fontSize = 10.sp, color = Mint, fontWeight = FontWeight.Bold, letterSpacing = 1.sp)
                }

                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(
                        modifier = Modifier
                            .size(36.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .background(PanelRaised),
                        contentAlignment = Alignment.Center
                    ) {
                        Text("▣", color = Accent, fontSize = 18.sp)
                    }
                    Spacer(Modifier.width(10.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(clipName, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
                        Text(
                            if (durationMs > 0L) formatTime(durationMs) + " source duration" else "Waiting for video",
                            color = Muted,
                            fontSize = 11.sp
                        )
                    }
                    Surface(color = PanelRaised, shape = RoundedCornerShape(8.dp)) {
                        Text("VIDEO", color = Mint, fontSize = 9.sp, modifier = Modifier.padding(horizontal = 8.dp, vertical = 5.dp))
                    }
                }

                HorizontalDivider(color = PanelRaised)

                if (durationMs > 500L) {
                    Text("Trim start", color = Muted, fontSize = 12.sp)
                    Slider(
                        value = trimStartMs.toFloat().coerceIn(0f, (trimEndMs - 250L).coerceAtLeast(0L).toFloat()),
                        onValueChange = { trimStartMs = it.toLong().coerceAtMost(trimEndMs - 250L) },
                        valueRange = 0f..(trimEndMs - 250L).coerceAtLeast(1L).toFloat()
                    )
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text(formatTime(trimStartMs), color = Accent, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                        Text("IN", color = Muted, fontSize = 10.sp)
                    }

                    Text("Trim end", color = Muted, fontSize = 12.sp)
                    Slider(
                        value = trimEndMs.toFloat().coerceIn((trimStartMs + 250L).toFloat(), durationMs.toFloat()),
                        onValueChange = { trimEndMs = it.toLong().coerceAtLeast(trimStartMs + 250L) },
                        valueRange = (trimStartMs + 250L).toFloat()..durationMs.toFloat()
                    )
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Text("OUT", color = Muted, fontSize = 10.sp)
                        Text(formatTime(trimEndMs), color = Accent, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }

                    Surface(color = PanelRaised, shape = RoundedCornerShape(10.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(11.dp),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("Selected duration", color = Muted, fontSize = 12.sp)
                            Text(formatTime(trimEndMs - trimStartMs), color = Mint, fontWeight = FontWeight.Bold, fontSize = 12.sp)
                        }
                    }
                } else {
                    Text("Import a video to unlock the trim controls.", color = Muted, fontSize = 12.sp)
                }
            }
        }

        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(18.dp),
            color = Panel
        ) {
            Column(modifier = Modifier.padding(15.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Export", fontSize = 17.sp, fontWeight = FontWeight.Bold)
                Text("MP4 • Save to Movies/CatCup • No watermark", color = Muted, fontSize = 11.sp)
                if (isExporting) {
                    LinearProgressIndicator(
                        modifier = Modifier.fillMaxWidth(),
                        color = Accent,
                        trackColor = PanelRaised
                    )
                }
                Button(
                    onClick = {
                        val uri = selectedUri
                        if (uri != null && durationMs > 500L && !isExporting) {
                            exportTrimmedVideo(
                                context = context,
                                uri = uri,
                                startMs = trimStartMs,
                                endMs = trimEndMs,
                                onStarted = {
                                    isExporting = true
                                    statusMessage = "Rendering your MP4..."
                                },
                                onFinished = { message ->
                                    isExporting = false
                                    statusMessage = message
                                }
                            )
                        }
                    },
                    enabled = selectedUri != null && durationMs > 500L && !isExporting,
                    modifier = Modifier.fillMaxWidth(),
                    colors = ButtonDefaults.buttonColors(containerColor = Accent),
                    shape = RoundedCornerShape(14.dp)
                ) {
                    if (isExporting) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(18.dp),
                            color = Color.White,
                            strokeWidth = 2.dp
                        )
                        Spacer(Modifier.width(9.dp))
                        Text("Exporting...")
                    } else {
                        Text("Export video  →", fontWeight = FontWeight.Bold)
                    }
                }
                Text(statusMessage, color = if (statusMessage.startsWith("Export failed")) Color(0xFFFF8D8D) else Muted, fontSize = 11.sp)
            }
        }

        Text(
            "CatCup is being built in public. Multi-track editing, effects, keyframes and audio tools are planned next.",
            modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp),
            color = Muted,
            fontSize = 11.sp
        )
    }
}

@OptIn(UnstableApi::class)
private fun exportTrimmedVideo(
    context: Context,
    uri: Uri,
    startMs: Long,
    endMs: Long,
    onStarted: () -> Unit,
    onFinished: (String) -> Unit
) {
    val outputFile = File(context.cacheDir, "catcup-" + System.currentTimeMillis() + ".mp4")
    val mediaItem = MediaItem.Builder()
        .setUri(uri)
        .setClippingConfiguration(
            MediaItem.ClippingConfiguration.Builder()
                .setStartPositionMs(startMs)
                .setEndPositionMs(endMs)
                .build()
        )
        .build()

    val listener = object : Transformer.Listener {
        override fun onCompleted(composition: Composition, exportResult: ExportResult) {
            Thread {
                try {
                    val savedUri = saveVideoToMovies(context, outputFile)
                    outputFile.delete()
                    (context as? ComponentActivity)?.runOnUiThread {
                        onFinished(
                            if (savedUri != null) {
                                "Done! Saved to Movies/CatCup."
                            } else {
                                "Export finished, but saving to Movies failed."
                            }
                        )
                    }
                } catch (error: Exception) {
                    outputFile.delete()
                    (context as? ComponentActivity)?.runOnUiThread {
                        onFinished("Export finished, but saving failed: " + (error.message ?: "Unknown error"))
                    }
                }
            }.start()
        }

        override fun onError(
            composition: Composition,
            exportResult: ExportResult,
            exportException: ExportException
        ) {
            outputFile.delete()
            onFinished("Export failed: " + (exportException.message ?: "Unsupported video"))
        }
    }

    try {
        onStarted()
        Transformer.Builder(context)
            .addListener(listener)
            .build()
            .start(mediaItem, outputFile.absolutePath)
    } catch (error: Exception) {
        outputFile.delete()
        onFinished("Export failed: " + (error.message ?: "Could not start export"))
    }
}

private fun saveVideoToMovies(context: Context, source: File): Uri? {
    val name = "CatCup-" + System.currentTimeMillis() + ".mp4"
    val values = ContentValues().apply {
        put(MediaStore.Video.Media.DISPLAY_NAME, name)
        put(MediaStore.Video.Media.MIME_TYPE, "video/mp4")
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            put(MediaStore.Video.Media.RELATIVE_PATH, Environment.DIRECTORY_MOVIES + "/CatCup")
            put(MediaStore.Video.Media.IS_PENDING, 1)
        }
    }

    val resolver = context.contentResolver
    val destination = resolver.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, values) ?: return null

    try {
        resolver.openOutputStream(destination, "w").use { output ->
            requireNotNull(output) { "Could not open destination video" }
            source.inputStream().use { input -> input.copyTo(output) }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val readyValues = ContentValues().apply {
                put(MediaStore.Video.Media.IS_PENDING, 0)
            }
            resolver.update(destination, readyValues, null, null)
        }
        return destination
    } catch (error: Exception) {
        resolver.delete(destination, null, null)
        throw error
    }
}

private fun queryDisplayName(context: Context, uri: Uri): String {
    val cursor = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
    cursor?.use {
        if (it.moveToFirst()) {
            val column = it.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (column >= 0) return it.getString(column) ?: "Imported video"
        }
    }
    return uri.lastPathSegment?.substringAfterLast('/') ?: "Imported video"
}

private fun formatTime(milliseconds: Long): String {
    val totalSeconds = (milliseconds / 1000L).coerceAtLeast(0L)
    val hours = totalSeconds / 3600L
    val minutes = (totalSeconds % 3600L) / 60L
    val seconds = totalSeconds % 60L
    return if (hours > 0L) {
        String.format(Locale.US, "%d:%02d:%02d", hours, minutes, seconds)
    } else {
        String.format(Locale.US, "%02d:%02d", minutes, seconds)
    }
}
