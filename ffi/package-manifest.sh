#!/usr/bin/env bash
#
# Print the Package.swift of a release, for the XCFramework zip at URL.
#
# Usage: ffi/package-manifest.sh URL CHECKSUM
set -euo pipefail

cat <<SWIFT
// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "CFSolve",
    platforms: [.iOS(.v15)],
    products: [.library(name: "CFSolve", targets: ["CFSolve"])],
    targets: [
        .binaryTarget(
            name: "CFSolve",
            url: "$1",
            checksum: "$2"
        )
    ]
)
SWIFT
