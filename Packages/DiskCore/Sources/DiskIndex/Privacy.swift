import Foundation

/// macOS asks the user before an app reads some folders: Desktop, Documents,
/// Downloads, iCloud Drive, photo, music and TV libraries, other apps' data,
/// removable and network volumes.
/// Without Full Disk Access, SuckMyDisk leaves those alone instead of raising
/// a dialog — during scans and, above all, during live updates.
public enum Privacy {
    /// Checked without a prompt: reading TCC's own database never asks, it just fails.
    public static var hasFullDiskAccess: Bool {
        let fd = open("/Library/Application Support/com.apple.TCC/TCC.db", O_RDONLY)
        guard fd >= 0 else { return false }
        close(fd)
        return true
    }

    /// Data-volume paths that may raise a consent dialog when read. An entry is a folder, or
    /// `<folder>/*<suffix>`: everything below the folder whose name ends in the suffix.
    static let promptingFolders: [String] = {
        let h = NSHomeDirectory()
        return [h + "/Desktop", h + "/Documents", h + "/Downloads", h + "/Library/Mobile Documents",
                h + "/Library/CloudStorage", h + "/Library/Containers", h + "/Library/Group Containers", "/Volumes",
                // Photos: libraries at any depth in Pictures (elsewhere macOS doesn't ask), and the one for Shared with You.
                h + "/Pictures/*.photoslibrary", h + "/Pictures/Photo Booth Library", h + "/Library/Photos/Libraries",
                // Music (iTunes before macOS 10.15) and TV, and what they cache.
                h + "/Music/Music", h + "/Music/iTunes", h + "/Movies/TV",
                h + "/Library/Caches/com.apple.Music", h + "/Library/Caches/com.apple.TV"]
            .map(Firmlinks.dataPath)
    }()

    /// Volumes mounted inside the data volume but outside /Volumes: autofs' /home, which every Mac
    /// has, or a network share in the home folder. A scan never counts other volumes, yet opening a
    /// network one to find out already asks. Reading the mount table doesn't.
    static func mountsInside() -> [String] {
        let n = getfsstat(nil, 0, MNT_NOWAIT)
        guard n > 0 else { return [] }
        // Room for a few mounted in between.
        var list = Array(repeating: statfs(), count: Int(n) + 8)
        let got = getfsstat(&list, Int32(list.count * MemoryLayout<statfs>.stride), MNT_NOWAIT)
        return list.prefix(Int(max(0, got))).compactMap { fs in
            let raw = withUnsafeBytes(of: fs.f_mntonname) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
            let path = Firmlinks.dataPath(raw)
            return path.hasPrefix(Firmlinks.dataRoot + "/") && !isInside(path, promptingFolders) ? path : nil
        }
    }

    public static var promptingRoots: [String] { promptingFolders + mountsInside() }

    /// Leave the prompting folders alone even with Full Disk Access (screenshot runs).
    nonisolated(unsafe) public static var alwaysSkip = false

    /// Folders to leave alone right now: none with Full Disk Access.
    public static func rootsToSkip() -> [String] { hasFullDiskAccess && !alwaysSkip ? [] : promptingRoots }

    /// Whether `rawPath` is one of `roots` or below one; see `promptingFolders` for what a root can be.
    /// The scanner's `is_skipped` applies the same rule.
    public static func isInside(_ rawPath: String, _ roots: [String]) -> Bool {
        roots.contains { root in
            guard root.utf8.contains(UInt8(ascii: "*")), let star = root.range(of: "/*") else {
                return rawPath == root || rawPath.hasPrefix(root + "/")
            }
            let folder = root[..<star.lowerBound] + "/"
            guard rawPath.hasPrefix(folder) else { return false }
            let suffix = root[star.upperBound...].lowercased()
            return rawPath.dropFirst(folder.count).split(separator: "/").contains { $0.lowercased().hasSuffix(suffix) }
        }
    }
}
