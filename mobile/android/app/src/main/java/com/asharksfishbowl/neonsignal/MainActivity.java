package com.asharksfishbowl.neonsignal;

import android.os.Bundle;
import android.os.PowerManager;
import com.getcapacitor.BridgeActivity;

/**
 * Hold a partial wake lock while backgrounded so Web Audio / FluidR3 can keep
 * playing after the display sleeps (Capacitor KeepRunning already leaves JS timers on).
 */
public class MainActivity extends BridgeActivity {
    private PowerManager.WakeLock audioWakeLock;

    @Override
    public void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        PowerManager pm = (PowerManager) getSystemService(POWER_SERVICE);
        if (pm != null) {
            audioWakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "neonsignal:audio");
            audioWakeLock.setReferenceCounted(false);
        }
    }

    @Override
    public void onPause() {
        if (audioWakeLock != null && !audioWakeLock.isHeld()) {
            // Cap at 3 hours — long enough for a session without holding forever if destroyed oddly.
            audioWakeLock.acquire(3L * 60L * 60L * 1000L);
        }
        super.onPause();
    }

    @Override
    public void onResume() {
        super.onResume();
        releaseAudioWakeLock();
    }

    @Override
    public void onDestroy() {
        releaseAudioWakeLock();
        super.onDestroy();
    }

    private void releaseAudioWakeLock() {
        if (audioWakeLock != null && audioWakeLock.isHeld()) {
            audioWakeLock.release();
        }
    }
}
