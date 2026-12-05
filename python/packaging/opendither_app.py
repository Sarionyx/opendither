"""Entry point for the standalone (PyInstaller) builds of the desktop app.

`--self-test` checks the frozen build without showing a window: the engine dithers an image and the
main window is constructed offscreen. CI runs it on every packaged app before publishing.
"""
import os
import sys


def self_test():
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    import numpy as np
    from PySide6.QtWidgets import QApplication

    import opendither as od
    from opendither.gui.window import MainWindow

    img = (np.arange(64 * 48 * 3) % 256).astype(np.uint8).reshape(48, 64, 3)
    for algo in ("floyd-steinberg", "riemersma", "dot-diffusion", "blue-noise"):
        od.dither(img, algorithm=algo)
    app = QApplication([])
    MainWindow()
    print(f"OpenDither {od.__version__} self-test ok (engine: {od.ENGINE})")
    app.quit()
    return 0


if __name__ == "__main__":
    if "--self-test" in sys.argv:
        # Never raise: a windowed build would show an error dialog and hang a CI runner.
        try:
            sys.exit(self_test())
        except Exception:
            import traceback

            log = os.environ.get("OPENDITHER_SELFTEST_LOG")
            if log:
                with open(log, "w", encoding="utf-8") as f:
                    traceback.print_exc(file=f)
            sys.exit(1)
    from opendither.gui import main

    sys.exit(main())
