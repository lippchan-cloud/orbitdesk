// Generate every size from the same original mark. Used only during packaging.
import AppKit
let dst = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
for side in [16,32,128,256,512] {
    for factor in [1,2] {
        let px = side * factor
        let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil,pixelsWide:px,pixelsHigh:px,
          bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,
          bytesPerRow:0,bitsPerPixel:0)!
        let g = NSGraphicsContext(bitmapImageRep:bitmap)!
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = g
        let c = g.cgContext
        c.scaleBy(x:CGFloat(px)/1024.0,y:CGFloat(px)/1024.0)
        let outer = NSBezierPath(roundedRect:NSRect(x:73,y:73,width:878,height:878),xRadius:196,yRadius:196)
        NSGradient(starting:NSColor(srgbRed:0.19,green:0.23,blue:0.25,alpha:1),ending:NSColor(srgbRed:0.035,green:0.05,blue:0.06,alpha:1))!.draw(in:outer,angle:-70)
        c.translateBy(x:512,y:512)
        c.setLineWidth(60)
        c.setStrokeColor(NSColor(srgbRed:0.76,green:0.97,blue:0.35,alpha:1).cgColor)
        c.strokeEllipse(in:CGRect(x:-247,y:-247,width:494,height:494))
        c.rotate(by:0.69)
        c.setLineWidth(53)
        c.strokeEllipse(in:CGRect(x:-392,y:-122,width:784,height:244))
        c.setFillColor(NSColor.white.cgColor)
        c.fillEllipse(in:CGRect(x:203,y:-58,width:116,height:116))
        NSGraphicsContext.restoreGraphicsState()
        let filename="icon_\(side)x\(side)"+(factor==2 ? "@2x":"")+".png"
        try bitmap.representation(using:.png,properties:[:])!.write(to:dst.appendingPathComponent(filename))
    }
}
