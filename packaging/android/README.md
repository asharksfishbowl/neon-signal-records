# Android sideload signing

`nsr-sideload.jks` is the **stable** release keystore used by
`scripts/package-android.sh` and the GitHub Release workflow.

## Why it is committed

GitHub Actions was regenerating a fresh keystore on every release when the
file was missing. Android then refused in-place updates (“App not installed”)
because the new APK was signed with a different certificate — users had to
uninstall first.

This keystore is intentional for FOSS GitHub sideloads. The store/key password
(`neonsignal`) is already in `mobile/android/app/build.gradle`.

## One-time migration

Anyone who installed an APK signed with an older ephemeral CI key must
**uninstall once**, then install a build signed with this key. Later updates
install over the top without uninstalling.

## Override (optional)

Set `ANDROID_KEYSTORE_BASE64` to a base64-encoded `.jks` (same alias/password
unless you also change `build.gradle`) to sign with a private key instead.
