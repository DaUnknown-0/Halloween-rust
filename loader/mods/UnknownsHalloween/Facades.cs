// What other mods look up by name: they ask the native part (mods/halloween/base/src/facade.rs), or hold what it writes here.
// Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using System;
using System.Reflection;
using UnityEngine;
using static UnknownsHalloween.Native;

namespace UnknownsHalloween;

internal static class Native
{
    /// <summary>A word and its arguments with tabs between them</summary>
    public static Func<string, string> Call;
    public static string Ask(params object[] a) => Call?.Invoke(string.Join('\t', a)) ?? "";
    /// <summary>The host gives a role, 255 takes it away.</summary>
    public static void Give(string what, byte id) => Ask("give", what, id);
    public static bool Mine(bool active, PlayerControl p) => active && p && p == PlayerControl.LocalPlayer;
}

public static class Xenomorph
{
    public static PlayerControl xenomorph; public static bool active;
    public static void SendSetXenomorph(byte id) => Give("xenomorph", id);
    public static bool IsLocalXenomorph() => Mine(active, xenomorph);
}
public static class Banshee
{
    public static PlayerControl banshee; public static bool active;
    public static void SendSetBanshee(byte id) => Give("banshee", id);
    public static bool IsLocalBanshee() => Mine(active, banshee);
}
public static class HwScaredyCat
{
    public static PlayerControl carrier; public static bool active;
    public static void SendSet(byte id) => Give("scaredy", id);
}
/// <summary>The kill scenes: "key|Label" each. PreviewFor answers null when it was sent.</summary>
public static class HalloweenCostumes
{
    public static string[] SceneList() => Ask("scenes").Split('\n', StringSplitOptions.RemoveEmptyEntries);
    public static string Preview(string key) => Ask("preview", key);
    public static string PreviewFor(string key, byte player) => Ask("previewfor", key, player) is { Length: > 0 } s ? s : null;
}
/// <summary>The ghost only the killer sees. A mod that keeps a stream clean looks for this field.</summary>
internal static class HwHauntedKiller
{
    private sealed class Scare { public GameObject Go; }
    private static Scare scare;
    internal static void Show(GameObject go) => scare = go ? new Scare { Go = go } : null;
}
/// <summary>That it is there tells Forgotten Fixes to keep the path of the last seconds: the angels of Hollowmere need it.</summary>
public static class HollowmereWorld { private static FieldInfo _positions; }
/// <summary>The films of this mod: Forgotten Fixes reads this address.</summary>
public static class IntroFilmSource { public const string Manifest = "https://raw.githubusercontent.com/DaUnknown-0/UnknownsHalloween-Assets/main/film/manifest.json"; }
