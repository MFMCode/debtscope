// swift-tools-version:5.5
import PackageDescription

let package = Package(
    name: "Demo",
    dependencies: [
        .package(url: "https://github.com/apple/swift-argument-parser.git", from: "1.2.0"),
        .package(url: "https://github.com/vapor/vapor", .exact("4.50.0")),
        .package(url: "https://user:SENTINELTOKEN123@example.invalid/org/private-kit.git", branch: "main"),
        .package(url: "https://github.com/pointfreeco/swift-snapshot-testing.git", revision: "0123456789abcdef0123456789abcdef01234567"),
    ],
    targets: [.target(name: "Demo")]
)
