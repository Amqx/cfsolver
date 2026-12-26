// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "CFSolve",
    platforms: [.iOS(.v15)],
    products: [.library(name: "CFSolve", targets: ["CFSolve"])],
    targets: [
        .binaryTarget(
            name: "CFSolve",
            url: "https://github.com/Amqx/cfsolver/releases/download/0.1.0/CFSolve.xcframework.zip",
            checksum: "e9ee84ccb3638b15a144005df59189e4b138b9c739dc45eadbe0fa7bb19c06a5"
        )
    ]
)
