r"""What 直播姬 gets: the cases of stream_obs.py, captured and put together by 直播姬's own copies of OBS's parts.

    python -I stream_livehime.py <folder with the exe, onnxruntime.dll, models, assets> <exe name> <直播姬's folder> <work folder>
                                 <report folder> [<采集方式: 2 is Windows Graphics Capture, 0 自动, 直播姬's default>]

直播姬 itself stops at its login window and is never started here. Its folder (C:\Program Files\bililive\livehime\<version>)
holds the parts that capture: obs.dll, libobs-d3d11.dll, libobs-winrt.dll and plugins\win-capture.dll. A process of this
script loads those and no others, makes a scene with two 窗口捕获 (the game, 直播画面 above it) as 直播姬 does, and hands back
the pixels of the scene. In a process of its own because OBS never lists the windows of the process it runs in.
First, as a control, the lobby alone: its capture is the lobby's picture.
Silent. No account, no login, no stream.
"""

import ctypes
import json
import multiprocessing
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

from PIL import Image, ImageTk

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_visible import record, user32  # noqa: E402
from stream_obs import CANVAS, differs, main, ordinary, whole_frame  # noqa: E402

P, S, I, U, B, F = ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int, ctypes.c_uint32, ctypes.c_bool, ctypes.c_float
# obs.h and graphics.h: the functions used, what they answer and what they take.
CALLS = {
    "obs_get_version_string": (S,), "obs_startup": (B, S, S, P), "obs_add_data_path": (None, S), "obs_reset_video": (I, P),
    "base_set_log_handler": (None, P, P), "obs_open_module": (I, P, S, S), "obs_init_module": (B, P),
    "obs_data_create_from_json": (P, S), "obs_data_release": (None, P), "obs_get_source_defaults": (P, S),
    "obs_data_get_int": (ctypes.c_longlong, P, S), "obs_data_get_bool": (B, P, S),
    "obs_enum_input_types": (B, ctypes.c_size_t, P), "obs_source_create": (P, S, S, P, P), "obs_source_update": (None, P, P), "obs_source_release": (None, P),
    "obs_source_remove": (None, P), "obs_source_get_width": (U, P), "obs_source_get_height": (U, P),
    "obs_source_video_render": (None, P), "obs_source_properties": (P, P), "obs_properties_destroy": (None, P),
    "obs_properties_first": (P, P), "obs_properties_get": (P, P, S), "obs_property_next": (B, P), "obs_property_name": (S, P),
    "obs_property_get_type": (I, P), "obs_property_list_item_count": (ctypes.c_size_t, P),
    "obs_property_list_item_name": (S, P, ctypes.c_size_t), "obs_property_list_item_string": (S, P, ctypes.c_size_t),
    "obs_property_list_item_int": (ctypes.c_longlong, P, ctypes.c_size_t),
    "obs_scene_create": (P, S), "obs_scene_get_source": (P, P), "obs_scene_add": (P, P, P), "obs_scene_release": (None, P),
    "obs_sceneitem_set_bounds_type": (None, P, I), "obs_sceneitem_set_bounds": (None, P, P), "obs_set_output_source": (None, U, P),
    "obs_enter_graphics": (None,), "obs_leave_graphics": (None,), "gs_texrender_create": (P, I, I),
    "gs_texrender_destroy": (None, P), "gs_texrender_begin": (B, P, U, U), "gs_texrender_end": (None, P),
    "gs_texrender_get_texture": (P, P), "gs_clear": (None, U, P, F, ctypes.c_uint8), "gs_ortho": (None, F, F, F, F, F, F),
    "gs_blend_state_push": (None,), "gs_blend_state_pop": (None,), "gs_reset_blend_state": (None,),
    "gs_stagesurface_create": (P, U, U, I), "gs_stagesurface_destroy": (None, P), "gs_stage_texture": (None, P, P),
    "gs_stagesurface_map": (B, P, P, P), "gs_stagesurface_unmap": (None, P),
}
RGBA = 3  # GS_RGBA
SCALE_INNER = 2  # OBS_BOUNDS_SCALE_INNER


class VideoInfo(ctypes.Structure):
    """obs_video_info."""
    _fields_ = [("graphics_module", S), ("fps_num", U), ("fps_den", U), ("base_width", U), ("base_height", U),
                ("output_width", U), ("output_height", U), ("output_format", I), ("adapter", U), ("gpu_conversion", B),
                ("colorspace", I), ("range", I), ("scale_type", I), ("spare", ctypes.c_uint8 * 64)]


class Host:
    """直播姬's libobs in this process: the scene and what it shows. `call` is the library, by function name."""

    def __init__(self, livehime: str, work: str) -> None:
        folder = Path(livehime)
        os.chdir(work)
        os.add_dll_directory(str(folder))
        # By full path first: later loads by bare name (obs.dll's own, win-capture's) then find these, never another OBS's.
        beside = 0x8  # LOAD_WITH_ALTERED_SEARCH_PATH: what they need comes from beside them
        library = ctypes.CDLL(str(folder / "obs.dll"), winmode=beside)
        self.parts = [library, *(ctypes.CDLL(str(folder / name), winmode=beside) for name in ("libobs-d3d11.dll", "libobs-winrt.dll"))]
        self.call = {}
        for name, (answer, *takes) in CALLS.items():
            function = getattr(library, name)
            function.restype, function.argtypes = answer, takes
            self.call[name] = function
        self.log = open("libobs.log", "w", encoding="utf-8", buffering=1)  # noqa: SIM115
        self.lock = threading.Lock()
        self.logger = ctypes.CFUNCTYPE(None, I, P, P, P)(self._log)
        self.call["base_set_log_handler"](ctypes.cast(self.logger, P), None)
        if not self.call["obs_startup"](b"zh-CN", None, None):
            raise RuntimeError("obs_startup answered false")
        effects = sorted(folder.parent.glob("**/default.effect"))
        for effect in effects:
            self.call["obs_add_data_path"](effect.parent.as_posix().encode() + b"/")
        # I420, BT.709, limited, bicubic, and five frames a second as in stream_obs.py; the first graphics adapter.
        video = VideoInfo(b"libobs-d3d11", 5, 1, *CANVAS, *CANVAS, 1, 0, True, 2, 1, 2)
        if answer := self.call["obs_reset_video"](ctypes.byref(video)):
            raise RuntimeError(f"obs_reset_video answered {answer}; default.effect: {effects}; {self.said()}")
        module = P()
        data = next(iter(folder.parent.glob("**/win-capture/locale")), folder / "data").parent
        if answer := self.call["obs_open_module"](ctypes.byref(module), (folder / "plugins" / "win-capture.dll").as_posix().encode(),
                                                  data.as_posix().encode()):
            raise RuntimeError(f"obs_open_module(win-capture) answered {answer}; {self.said()}")
        if not self.call["obs_init_module"](module):
            raise RuntimeError(f"obs_init_module(win-capture) answered false; {self.said()}")
        self.scenes, self.sources, self.inside = {}, {}, {}

    def _log(self, level: int, text: int, arguments: int, _: int) -> None:
        line = ctypes.create_string_buffer(4096)
        # By its name as a string: two underscores in a class's code mean something else to Python.
        write = getattr(ctypes.cdll.ucrtbase, "__stdio_common_vsprintf")  # noqa: B009
        write(ctypes.c_uint64(2), line, ctypes.c_size_t(4096), P(text), None, P(arguments))
        with self.lock:
            self.log.write(f"{level} {line.value.decode('utf-8', 'replace')}\n")

    def said(self) -> str:
        return Path("libobs.log").read_text(encoding="utf-8")[-1500:]

    def about(self) -> dict:
        """The version in obs.dll, and the 窗口捕获 settings win-capture.dll has, with its defaults."""
        source = self.call["obs_source_create"](b"window_capture", b"about", None, None)
        defaults = self.call["obs_get_source_defaults"](b"window_capture")
        properties = self.call["obs_source_properties"](source)
        settings, item = {}, P(self.call["obs_properties_first"](properties))
        while item:
            name = self.call["obs_property_name"](item)
            kind = self.call["obs_property_get_type"](item)
            if kind == 1:  # OBS_PROPERTY_BOOL
                settings[name.decode()] = self.call["obs_data_get_bool"](defaults, name)
            elif kind in (2, 6) and name != b"window":  # OBS_PROPERTY_INT, OBS_PROPERTY_LIST
                choices = [f"{self.call['obs_property_list_item_int'](item, i)} {self.call['obs_property_list_item_name'](item, i).decode()}"
                           for i in range(self.call["obs_property_list_item_count"](item))] if kind == 6 else []
                settings[name.decode()] = [self.call["obs_data_get_int"](defaults, name), choices]
            if not self.call["obs_property_next"](ctypes.byref(item)):
                break
        self.call["obs_properties_destroy"](properties)
        self.call["obs_data_release"](defaults)
        self.call["obs_source_remove"](source)
        self.call["obs_source_release"](source)
        kinds, kind = [], S()
        while self.call["obs_enum_input_types"](len(kinds), ctypes.byref(kind)):
            kinds.append(kind.value.decode())
        return {"kinds": kinds, "version": self.call["obs_get_version_string"]().decode(), "settings": settings}

    def scene(self, name: str) -> None:
        self.scenes[name] = self.call["obs_scene_create"](name.encode())
        self.sources[name] = self.call["obs_scene_get_source"](self.scenes[name])
        self.inside[name] = []
        self.call["obs_set_output_source"](0, self.sources[name])

    def remove(self, name: str) -> None:
        if name not in self.scenes:
            return
        self.call["obs_set_output_source"](0, None)
        for inner in self.inside.pop(name):
            source = self.sources.pop(inner)
            self.call["obs_source_remove"](source)
            self.call["obs_source_release"](source)
        del self.sources[name]
        self.call["obs_scene_release"](self.scenes.pop(name))

    def capture(self, scene: str, name: str, wanted: str, method: int) -> tuple[bool, list[str]]:
        def settings(**values: object) -> int:
            return self.call["obs_data_create_from_json"](json.dumps(values).encode())

        made = settings(method=method, client_area=True, cursor=False)
        source = self.call["obs_source_create"](b"window_capture", name.encode(), made, None)
        self.call["obs_data_release"](made)
        self.sources[name] = source
        self.inside[scene].append(name)
        properties = self.call["obs_source_properties"](source)
        windows = self.call["obs_properties_get"](properties, b"window")
        offered = [((self.call["obs_property_list_item_name"](windows, i) or b"").decode(),
                    (self.call["obs_property_list_item_string"](windows, i) or b"").decode())
                   for i in range(self.call["obs_property_list_item_count"](windows))]
        self.call["obs_properties_destroy"](properties)
        pick = next((value for shown, value in offered if wanted in shown), None)
        if pick is not None:
            chosen = settings(window=pick, priority=1)
            self.call["obs_source_update"](source, chosen)
            self.call["obs_data_release"](chosen)
            item = self.call["obs_scene_add"](self.scenes[scene], source)
            self.call["obs_sceneitem_set_bounds_type"](item, SCALE_INNER)
            self.call["obs_sceneitem_set_bounds"](item, (F * 2)(*CANVAS))
        return pick is not None, [shown for shown, _ in offered]

    def picture(self, name: str) -> tuple[int, int, bytes]:
        """What the source or scene shows now, drawn by libobs over black: width, height, RGBA."""
        source, call = self.sources[name], self.call
        call["obs_enter_graphics"]()
        try:
            width, height = call["obs_source_get_width"](source), call["obs_source_get_height"](source)
            if not width or not height:
                raise RuntimeError(f"{name} has no picture ({width}x{height}); {self.said()}")
            target, stage = call["gs_texrender_create"](RGBA, 0), call["gs_stagesurface_create"](width, height, RGBA)
            try:
                if not call["gs_texrender_begin"](target, width, height):
                    raise RuntimeError("gs_texrender_begin answered false")
                # vec4 is an aligned __m128 in libobs.
                room = ctypes.create_string_buffer(32)
                black = (F * 4).from_buffer(room, -ctypes.addressof(room) % 16)
                black[:] = (0, 0, 0, 1)
                call["gs_clear"](1, ctypes.byref(black), 0, 0)
                call["gs_ortho"](0, width, 0, height, -100, 100)
                call["gs_blend_state_push"]()
                call["gs_reset_blend_state"]()
                call["obs_source_video_render"](source)
                call["gs_blend_state_pop"]()
                call["gs_texrender_end"](target)
                call["gs_stage_texture"](stage, call["gs_texrender_get_texture"](target))
                data, pitch = P(), U()
                if not call["gs_stagesurface_map"](stage, ctypes.byref(data), ctypes.byref(pitch)):
                    raise RuntimeError("gs_stagesurface_map answered false")
                pixels = b"".join(ctypes.string_at(data.value + row * pitch.value, width * 4) for row in range(height))
                call["gs_stagesurface_unmap"](stage)
            finally:
                call["gs_stagesurface_destroy"](stage)
                call["gs_texrender_destroy"](target)
        finally:
            call["obs_leave_graphics"]()
        return width, height, pixels


def serve(pipe, livehime: str, work: str) -> None:  # noqa: ANN001
    """The process with 直播姬's parts: answers (method, arguments) until told to stop."""
    host = None
    while True:
        name, *arguments = ("start",) if host is None else pipe.recv()
        if name == "stop":
            os._exit(0)  # libobs is not taken down: the machine or the run ends here
        try:
            if host is None:
                host = Host(livehime, work)
                answer = host.about()
            else:
                answer = getattr(host, name)(*arguments)
            pipe.send((True, answer))
        except Exception as error:  # noqa: BLE001
            pipe.send((False, f"{type(error).__name__}: {error}"))
            if host is None:
                os._exit(1)


class Livehime:
    """stream_obs.py's Obs with 直播姬's own parts behind it."""

    def __init__(self, package: Path, folder: Path) -> None:
        folder.mkdir(parents=True, exist_ok=True)
        self.folder, self.method = folder, int(sys.argv[6]) if len(sys.argv) > 6 else 2
        for name in ("obs.dll", "libobs-d3d11.dll", "libobs-winrt.dll", r"plugins\win-capture.dll"):
            got = subprocess.run(["powershell", "-NoProfile", "-Command", f"(Get-Item '{package / name}').VersionInfo.FileVersion"],
                                 capture_output=True, text=True, check=False)
            print(f"  {package / name}: file version {got.stdout.strip() or 'none'}")
        context = multiprocessing.get_context("spawn")
        self.pipe, theirs = context.Pipe()
        self.proc = context.Process(target=serve, args=(theirs, str(package), str(folder)), daemon=True)
        self.proc.start()
        theirs.close()
        about = self.answer(120)
        self.version = f"{about['kinds']} {about['version']}, 直播姬's own obs.dll; its 窗口捕获 and defaults: {about['settings']}"

    def answer(self, seconds: float = 60):  # noqa: ANN201
        try:
            if not self.pipe.poll(seconds):
                raise RuntimeError(f"直播姬's libobs did not answer in {seconds} s")
            ok, answer = self.pipe.recv()
        except (EOFError, OSError) as error:
            self.proc.join(5)
            log = self.folder / "libobs.log"
            raise RuntimeError(f"the process with 直播姬's libobs ended, exit code {self.proc.exitcode}; its log: "
                               f"{log.read_text(encoding='utf-8')[-1500:] if log.exists() else 'none'}") from error
        if not ok:
            raise RuntimeError(answer)
        return answer

    def ask(self, *request: object):  # noqa: ANN201
        self.pipe.send(request)
        return self.answer()

    def scene(self, name: str) -> None:
        self.ask("scene", name)

    def remove(self, name: str) -> None:
        self.ask("remove", name)

    def capture(self, scene: str, name: str, wanted: str) -> tuple[bool, list[str]]:
        return self.ask("capture", scene, name, wanted, self.method)

    def picture(self, source: str, **size: int) -> Image.Image:
        width, height, pixels = self.ask("picture", source)
        picture = Image.frombuffer("RGBA", (width, height), pixels, "raw", "RGBA", 0, 1).convert("RGB")
        return picture.resize((size["imageWidth"], size["imageHeight"]), Image.BILINEAR) if size else picture

    def keep_log(self, report: Path) -> None:
        (report / "obs-log.txt").write_bytes((self.folder / "libobs.log").read_bytes())

    def stop(self) -> None:
        if self.proc.is_alive():
            self.pipe.send(("stop",))
            self.proc.join(10)
        self.proc.kill()


def lobby_alone(obs: Livehime, root, report: Path) -> None:  # noqa: ANN001
    """The control: a plain window's capture is the picture that window shows."""
    want = whole_frame(root.photo.width(), root.photo.height())
    root.photo = ImageTk.PhotoImage(want)
    next(iter(root.tk.winfo_children())).configure(image=root.photo)
    root.tk.title("MuMu 模拟器 (control)")
    root.pump(0.5)
    ordinary(user32.GetAncestor(root.tk.winfo_id(), 2))  # GA_ROOT
    obs.scene("对照")
    try:
        offered, names = obs.capture("对照", "大厅", "MuMu 模拟器")
        if not offered:
            record("control: a plain window is captured", False, f"not among {names}")
            return
        end = time.time() + 15
        while True:
            root.pump(1.0)
            try:
                got = obs.picture("大厅")
                away = differs(want, got) if got.size == want.size else 1.0
            except RuntimeError:  # no frame yet
                got, away = None, 1.0
            if away < 0.02 or time.time() > end:
                break
        if got:
            got.save(report / "obs-control.png")
        record("control: a plain window is captured", away < 0.02,
               f"{away:.2%} of the capture ({got.size if got else 'none'}) is not the lobby's picture {want.size}")
    finally:
        obs.remove("对照")


if __name__ == "__main__":
    sys.exit(main(Livehime, lobby_alone))
