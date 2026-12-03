import Foundation
import Testing

@testable import Localsmith

@Test func coreSitsNextToTheApp() {
    let app = URL(fileURLWithPath: "/Applications/Localsmith.app/Contents/MacOS/Localsmith")
    #expect(AppInfo.coreURL(appExecutable: app).path == "/Applications/Localsmith.app/Contents/MacOS/localsmith-core")
}
