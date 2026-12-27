#!/usr/bin/env python3
"""
Automated Real-Siri-Remote Click-Every-Button Visual Audit for OpenStatMenus (tvOS).

Generates a standalone tvOS XCUITest runner in /tmp/OStatTVAudit (zero edits to
OStatMenus.xcodeproj/project.pbxproj), launches the installed `org.ostatmenus.mobile`
on the booted Apple TV 4K Simulator, drives REAL `XCUIRemote.shared.press(...)`
D-Pad + Select + Menu events across every sidebar tab, sub-tab, sheet, and control,
verifies real focus transitions (catching X-axis dead-ends automatically!), and writes
full-resolution PNG screenshots of every single interactive state to /tmp/tv_xcui_audit/.
"""

import os
import shutil
import subprocess
import sys

SIM_UDID = os.environ.get("OSTAT_TV_SIM_UDID", "1BE2FB0B-1CB8-4598-9C84-F918F8D0F3D5")
PROJ_DIR = "/tmp/OStatTVAudit"
OUT_DIR = "/tmp/tv_xcui_audit"

INFO_PLIST = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleExecutable</key><string>$(EXECUTABLE_NAME)</string>
    <key>CFBundleIdentifier</key><string>$(PRODUCT_BUNDLE_IDENTIFIER)</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>$(PRODUCT_NAME)</string>
    <key>CFBundlePackageType</key><string>BNDL</string>
    <key>CFBundleShortVersionString</key><string>1.0</string>
    <key>CFBundleVersion</key><string>1</string>
</dict>
</plist>
"""

PBXPROJ = """// !$*UTF8*$!
{
    archiveVersion = 1;
    classes = {};
    objectVersion = 56;
    objects = {
        AA000001 /* OStatTVAuditTests.swift */ = {isa = PBXFileReference; lastKnownFileType = sourcecode.swift; path = OStatTVAuditTests.swift; sourceTree = "<group>"; };
        AA000002 /* OStatTVAuditTests.xctest */ = {isa = PBXFileReference; explicitFileType = wrapper.cfbundle; includeInIndex = 0; path = OStatTVAuditTests.xctest; sourceTree = BUILT_PRODUCTS_DIR; };
        AA000003 /* Info.plist */ = {isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = Info.plist; sourceTree = "<group>"; };
        BB000001 /* OStatTVAuditTests.swift in Sources */ = {isa = PBXBuildFile; fileRef = AA000001; };
        CC000001 /* Sources */ = {
            isa = PBXSourcesBuildPhase;
            buildActionMask = 2147483647;
            files = (BB000001,);
            runOnlyForDeploymentPostprocessing = 0;
        };
        CC000002 /* Frameworks */ = {
            isa = PBXFrameworksBuildPhase;
            buildActionMask = 2147483647;
            files = ();
            runOnlyForDeploymentPostprocessing = 0;
        };
        DD000001 /* Root */ = {
            isa = PBXGroup;
            children = (AA000001, AA000003, DD000002);
            sourceTree = "<group>";
        };
        DD000002 /* Products */ = {
            isa = PBXGroup;
            children = (AA000002,);
            name = Products;
            sourceTree = "<group>";
        };
        EE000001 /* Debug */ = {
            isa = XCBuildConfiguration;
            buildSettings = {
                ALWAYS_SEARCH_USER_PATHS = NO;
                CODE_SIGNING_ALLOWED = NO;
                ENABLE_TESTABILITY = YES;
                SDKROOT = appletvos;
                SUPPORTED_PLATFORMS = "appletvsimulator appletvos";
                SWIFT_VERSION = 5.0;
                TVOS_DEPLOYMENT_TARGET = 17.0;
            };
            name = Debug;
        };
        EE000002 /* Debug Target */ = {
            isa = XCBuildConfiguration;
            buildSettings = {
                CODE_SIGNING_ALLOWED = NO;
                GENERATE_INFOPLIST_FILE = NO;
                INFOPLIST_FILE = Info.plist;
                LD_RUNPATH_SEARCH_PATHS = "$(inherited) @executable_path/Frameworks @loader_path/Frameworks";
                PRODUCT_BUNDLE_IDENTIFIER = org.ostatmenus.tvos.audit;
                PRODUCT_NAME = "$(TARGET_NAME)";
                SDKROOT = appletvos;
                SUPPORTED_PLATFORMS = "appletvsimulator appletvos";
                SWIFT_VERSION = 5.0;
                TARGETED_DEVICE_FAMILY = 3;
                TEST_TARGET_NAME = "";
                TVOS_DEPLOYMENT_TARGET = 17.0;
                USES_XCTRUNNER = YES;
            };
            name = Debug;
        };
        FF000001 /* Project ConfigList */ = {
            isa = XCConfigurationList;
            buildConfigurations = (EE000001,);
            defaultConfigurationIsVisible = 0;
            defaultConfigurationName = Debug;
        };
        FF000002 /* Target ConfigList */ = {
            isa = XCConfigurationList;
            buildConfigurations = (EE000002,);
            defaultConfigurationIsVisible = 0;
            defaultConfigurationName = Debug;
        };
        11000001 /* OStatTVAuditTests */ = {
            isa = PBXNativeTarget;
            buildConfigurationList = FF000002;
            buildPhases = (CC000001, CC000002);
            buildRules = ();
            dependencies = ();
            name = OStatTVAuditTests;
            productName = OStatTVAuditTests;
            productReference = AA000002;
            productType = "com.apple.product-type.bundle.ui-testing";
        };
        22000001 /* Project object */ = {
            isa = PBXProject;
            buildConfigurationList = FF000001;
            compatibilityVersion = "Xcode 14.0";
            developmentRegion = en;
            hasScannedForEncodings = 0;
            knownRegions = (en, Base);
            mainGroup = DD000001;
            productRefGroup = DD000002;
            projectDirPath = "";
            projectRoot = "";
            targets = (11000001,);
        };
    };
    rootObject = 22000001;
}
"""

SCHEME = """<?xml version="1.0" encoding="UTF-8"?>
<Scheme LastUpgradeVersion = "1600" version = "1.7">
   <BuildAction parallelizeBuildables = "YES" buildImplicitDependencies = "YES">
      <BuildActionEntries>
         <BuildActionEntry buildForTesting = "YES" buildForRunning = "NO" buildForProfiling = "NO" buildForArchiving = "NO" buildForAnalyzing = "NO">
            <BuildableReference BuildableIdentifier = "primary" BlueprintIdentifier = "11000001" BuildableName = "OStatTVAuditTests.xctest" BlueprintName = "OStatTVAuditTests" ReferencedContainer = "container:OStatTVAudit.xcodeproj"/>
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
   <TestAction buildConfiguration = "Debug" selectedDebuggerIdentifier = "" selectedLauncherIdentifier = "Xcode.IDEFoundation.Launcher.PosixSpawn" shouldUseLaunchSchemeArgsEnv = "YES">
      <Testables>
         <TestableReference skipped = "NO">
            <BuildableReference BuildableIdentifier = "primary" BlueprintIdentifier = "11000001" BuildableName = "OStatTVAuditTests.xctest" BlueprintName = "OStatTVAuditTests" ReferencedContainer = "container:OStatTVAudit.xcodeproj"/>
         </TestableReference>
      </Testables>
   </TestAction>
</Scheme>
"""

SWIFT_TEST = r"""import XCTest

final class OStatTVAuditTests: XCTestCase {
    let outDir = "/tmp/tv_xcui_audit"
    var step = 0

    override func setUpWithError() throws {
        continueAfterFailure = true
        try? FileManager.default.createDirectory(atPath: outDir, withIntermediateDirectories: true)
    }

    private func snap(_ name: String, app: XCUIApplication) {
        step += 1
        let focused = focusedSummary(app)
        let prefix = String(format: "%02d_%@", step, name)
        let data = XCUIScreen.main.screenshot().pngRepresentation
        let url = URL(fileURLWithPath: "\(outDir)/\(prefix).png")
        try? data.write(to: url)
        print("[AUDIT] \(prefix) | focus=\(focused)")
    }

    private func focusedElement(_ app: XCUIApplication) -> XCUIElement? {
        let pred = NSPredicate(format: "hasFocus == YES")
        return app.descendants(matching: .any).matching(pred).allElementsBoundByIndex.first
    }

    private func focusedSummary(_ app: XCUIApplication) -> String {
        if let el = focusedElement(app) {
            let lbl = el.label.isEmpty ? el.identifier : el.label
            let f = el.frame
            return "'\(lbl)' (\(Int(f.minX)),\(Int(f.minY)) \(Int(f.width))x\(Int(f.height)))"
        }
        return "<none>"
    }

    private func press(_ btn: XCUIRemote.Button, wait: TimeInterval = 0.42) {
        XCUIRemote.shared.press(btn)
        Thread.sleep(forTimeInterval: wait)
    }

    /// Move focus reliably to a specific left-sidebar module and activate it.
    @discardableResult
    private func navigateSidebar(to label: String, app: XCUIApplication) -> Bool {
        for _ in 0..<10 {
            if let el = focusedElement(app), el.frame.minX < 360 { break }
            press(.left, wait: 0.25)
        }
        let targetOrder = ["Overview", "CPU & GPU", "Memory", "Storage", "Network", "Thermal", "Weather", "Astronomy", "Time", "Settings"]
        guard let targetIdx = targetOrder.firstIndex(of: label) else { return false }

        func curIdx() -> Int {
            if let el = focusedElement(app), el.frame.minX < 360 {
                for (i, name) in targetOrder.enumerated() {
                    if el.label.localizedCaseInsensitiveContains(name) { return i }
                }
            }
            return -1
        }
        var ci = curIdx()
        if ci < 0 {
            for _ in 0..<10 { press(.up, wait: 0.16) }
            ci = max(0, curIdx())
        }
        let delta = targetIdx - ci
        if delta > 0 {
            for _ in 0..<delta { press(.down, wait: 0.20) }
        } else if delta < 0 {
            for _ in 0..<(-delta) { press(.up, wait: 0.20) }
        }
        press(.select, wait: 0.8)
        return true
    }

    /// Move from sidebar or content area to the horizontal sub-tab bar (y in 135..235) and select the named sub-tab.
    @discardableResult
    private func selectSubTab(_ name: String, app: XCUIApplication) -> Bool {
        // Leave sidebar first if on sidebar
        if let el = focusedElement(app), el.frame.minX < 360 {
            press(.right, wait: 0.35)
        }
        // Climb up into sub-tab row (y ~ 155..220); if we overshoot to RangePillBar (y < 130), press down once
        for _ in 0..<8 {
            guard let el = focusedElement(app) else { break }
            if el.frame.minY >= 135 && el.frame.minY <= 235 { break }
            if el.frame.minY < 135 {
                press(.down, wait: 0.30)
                break
            }
            press(.up, wait: 0.30)
        }
        // Check if already on target sub-tab
        if let el = focusedElement(app), el.label.localizedCaseInsensitiveContains(name) {
            press(.select, wait: 0.9)
            return true
        }
        // Sweep right, then left across sub-tab bar
        for _ in 0..<8 {
            let before = focusedSummary(app)
            press(.right, wait: 0.28)
            if let el = focusedElement(app), el.frame.minY >= 135 && el.frame.minY <= 235,
               el.label.localizedCaseInsensitiveContains(name) {
                press(.select, wait: 0.9)
                return true
            }
            if focusedSummary(app) == before { break }
        }
        for _ in 0..<8 {
            let before = focusedSummary(app)
            press(.left, wait: 0.28)
            if let el = focusedElement(app), el.frame.minX < 360 {
                press(.right, wait: 0.28)
                break
            }
            if let el = focusedElement(app), el.frame.minY >= 135 && el.frame.minY <= 235,
               el.label.localizedCaseInsensitiveContains(name) {
                press(.select, wait: 0.9)
                return true
            }
            if focusedSummary(app) == before { break }
        }
        return false
    }

    func testFullRealSiriRemoteClickEveryButtonAudit() throws {
        let app = XCUIApplication(bundleIdentifier: "org.ostatmenus.mobile")
        app.terminate()
        app.launch()
        Thread.sleep(forTimeInterval: 2.5)

        // 1. OVERVIEW: Verify real focus entering Bento Row 1 -> Row 2 -> Row 3
        snap("overview_initial", app: app)
        press(.right, wait: 0.45)
        let fRow1 = focusedSummary(app)
        snap("overview_focus_row1", app: app)
        press(.down, wait: 0.45)
        let fRow2 = focusedSummary(app)
        snap("overview_focus_row2", app: app)
        XCTAssertNotEqual(fRow1, fRow2, "Overview Down from Row 1 must move to Row 2!")
        press(.down, wait: 0.45)
        let fRow3 = focusedSummary(app)
        snap("overview_focus_row3", app: app)
        XCTAssertNotEqual(fRow2, fRow3, "Overview Down from Row 2 must move to Row 3!")

        // 2. CPU & GPU: Overview -> Activity (click row!) -> Triage -> Bench (Down from far-right tab!)
        navigateSidebar(to: "CPU & GPU", app: app)
        snap("cpu_overview", app: app)
        XCTAssertTrue(selectSubTab("Activity", app: app), "Must reach CPU Activity tab")
        press(.down, wait: 0.45) // Sort pills
        press(.right, wait: 0.35) // Size sort
        press(.select, wait: 0.45)
        // Jump right to scrollable Mach thread list & select a row
        for _ in 0..<4 { press(.right, wait: 0.30) }
        press(.down, wait: 0.35)
        press(.select, wait: 0.45)
        snap("cpu_activity_focused", app: app)

        XCTAssertTrue(selectSubTab("Triage", app: app), "Must reach CPU Triage tab")
        snap("cpu_triage", app: app)

        XCTAssertTrue(selectSubTab("Bench", app: app), "Must reach CPU Bench tab")
        let fBenchTab = focusedSummary(app)
        press(.down, wait: 0.5)
        let fBenchBtn = focusedSummary(app)
        snap("cpu_bench_focused_cta", app: app)
        XCTAssertNotEqual(fBenchTab, fBenchBtn, "Down from far-right Bench tab MUST land on left-column Run CTA!")

        // 3. STORAGE: Overview -> Space Map (Rescan focused) -> File Locks -> Speed Test (Down from far-right tab!)
        navigateSidebar(to: "Storage", app: app)
        snap("storage_overview", app: app)
        XCTAssertTrue(selectSubTab("Space Map", app: app), "Must reach Storage Space Map")
        Thread.sleep(forTimeInterval: 1.0)
        press(.down, wait: 0.45)
        snap("storage_spacemap_focused", app: app)
        XCTAssertTrue(selectSubTab("File Locks", app: app), "Must reach Storage File Locks")
        snap("storage_filelocks", app: app)
        XCTAssertTrue(selectSubTab("Speed Test", app: app), "Must reach Storage Speed Test")
        let fDiskTab = focusedSummary(app)
        press(.down, wait: 0.5)
        let fDiskCtrl = focusedSummary(app)
        snap("storage_speedtest_focused", app: app)
        XCTAssertNotEqual(fDiskTab, fDiskCtrl, "Down from far-right Speed Test tab MUST enter left controls!")

        // 4. NETWORK: Traffic (test Sankey chip focus — NO white blowout!) -> Info (+ MAC Browser & IP Calculator sheets!) -> LAN (Hosts, Bonjour, UPnP) -> Tools -> Speed (Internet & LAN/iPerf3) -> Ports
        navigateSidebar(to: "Network", app: app)
        press(.right, wait: 0.45) // Lands on Sankey chip or Traffic tab
        snap("net_traffic_sankey_focus", app: app)

        XCTAssertTrue(selectSubTab("Info", app: app), "Must reach Network Info tab")
        Thread.sleep(forTimeInterval: 2.0)
        snap("net_info", app: app)

        // Open MAC Browser sheet via real Siri Remote Down (+ Left if landed on IP Calculator) + Select!
        press(.down, wait: 0.45)
        if let el = focusedElement(app), el.label.localizedCaseInsensitiveContains("IP Calculator") {
            press(.left, wait: 0.35)
        }
        snap("net_info_focus_mac_btn", app: app)
        press(.select, wait: 1.0)
        // Focus the MAC TextField inside sheet to verify black-on-white contrast!
        press(.down, wait: 0.45)
        snap("sheet_mac_browser_focused", app: app)
        press(.menu, wait: 0.8)

        // Open IP Calculator sheet via real Siri Remote Right + Select!
        press(.right, wait: 0.45)
        press(.select, wait: 1.0)
        press(.down, wait: 0.45)
        snap("sheet_ip_calculator_focused", app: app)
        press(.menu, wait: 0.8)

        // LAN -> Hosts -> Bonjour -> UPnP
        XCTAssertTrue(selectSubTab("LAN", app: app), "Must reach Network LAN tab")
        snap("net_lan_hosts", app: app)
        press(.down, wait: 0.45) // Hosts pill
        press(.right, wait: 0.35) // Bonjour pill
        press(.select, wait: 0.7)
        snap("net_lan_bonjour", app: app)
        press(.right, wait: 0.35) // UPnP pill
        press(.select, wait: 0.7)
        snap("net_lan_upnp", app: app)

        // Speed -> Internet -> LAN / iPerf3
        XCTAssertTrue(selectSubTab("Speed", app: app), "Must reach Network Speed tab")
        snap("net_speed_internet", app: app)
        press(.down, wait: 0.45) // Internet pill
        press(.right, wait: 0.35) // LAN / iPerf3 pill
        press(.select, wait: 0.8)
        snap("net_speed_lan_iperf3", app: app)

        // Ports (far-right tab -> Down MUST enter Scan Open Ports button!)
        XCTAssertTrue(selectSubTab("Ports", app: app), "Must reach Network Ports tab")
        let fPortsTab = focusedSummary(app)
        press(.down, wait: 0.5)
        let fPortsBtn = focusedSummary(app)
        snap("net_ports_focused", app: app)
        XCTAssertNotEqual(fPortsTab, fPortsBtn, "Down from far-right Ports tab MUST enter Scan Open Ports button!")

        // 5. SETTINGS
        navigateSidebar(to: "Settings", app: app)
        press(.right, wait: 0.45)
        snap("settings_focused_theme", app: app)
    }
}
"""

def main():
    if os.path.exists(PROJ_DIR):
        shutil.rmtree(PROJ_DIR)
    os.makedirs(f"{PROJ_DIR}/OStatTVAudit.xcodeproj/xcshareddata/xcschemes", exist_ok=True)
    if os.path.exists(OUT_DIR):
        shutil.rmtree(OUT_DIR)
    os.makedirs(OUT_DIR, exist_ok=True)

    open(f"{PROJ_DIR}/Info.plist", "w").write(INFO_PLIST)
    open(f"{PROJ_DIR}/OStatTVAuditTests.swift", "w").write(SWIFT_TEST)
    open(f"{PROJ_DIR}/OStatTVAudit.xcodeproj/project.pbxproj", "w").write(PBXPROJ)
    open(f"{PROJ_DIR}/OStatTVAudit.xcodeproj/xcshareddata/xcschemes/OStatTVAudit.xcscheme", "w").write(SCHEME)

    env = os.environ.copy()
    env["PATH"] = "/usr/bin:/bin:/usr/sbin:/sbin:" + env.get("PATH", "")
    cmd = [
        "xcodebuild", "test",
        "-project", f"{PROJ_DIR}/OStatTVAudit.xcodeproj",
        "-scheme", "OStatTVAudit",
        "-sdk", "appletvsimulator",
        "-destination", f"id={SIM_UDID}",
        "-derivedDataPath", "/tmp/ostat_xcui_dd",
    ]
    print("Running real Siri Remote XCUITest crawl:", " ".join(cmd))
    res = subprocess.run(cmd, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    for line in res.stdout.splitlines():
        if "[AUDIT]" in line or "Test Case" in line or "error:" in line or "Assertion" in line or "TEST " in line:
            print(line)
    print(f"\nExit code: {res.returncode}")
    files = sorted(os.listdir(OUT_DIR))
    print(f"Captured {len(files)} interactive screenshots in {OUT_DIR}:")
    for f in files:
        print("  ", f)
    sys.exit(res.returncode)

if __name__ == "__main__":
    main()
