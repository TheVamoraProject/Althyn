# Althyn on Droidian

Droidian phones have no DRM/KMS; the compositor's `hwc` backend
(`compositor/src/backend/hwc.rs`) drives the screen through libhybris.

```sh
./droidian/install.sh          # dependencies, build, install
sudo althyn-switch althyn      # logout or reboot returns to Phosh
journalctl -u althyn -b        # logs
```

Not done yet: screen rotation, external displays, XWayland GPU acceleration.
