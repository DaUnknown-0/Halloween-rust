// Loader only: BepInEx needs a .NET plugin, the mod itself is native/halloween.dll. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
using BepInEx;

namespace UnknownsHalloween;

[BepInPlugin("com.daunknown.unknownshalloween", "Unknown's Halloween", "2.0.0")]
[BepInProcess("Among Us.exe")]
[BepInDependency("me.eisbison.theotherroles")]
[BepInDependency("com.tormod.unknownscollection")]
[BepInDependency("com.daunknown0.atlas", BepInDependency.DependencyFlags.SoftDependency)]
public class HalloweenPlugin : TorRust.RustPlugin
{
    protected override string Native => "halloween";
}
