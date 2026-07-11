fn main() {
    for d in toupcam::enumerate() {
        let m = &d.model;
        println!("name: {:?}", d.display_name);
        println!("flags: {:#018x}", m.flags);
        println!("USB30 (native 3.0 link):          {}", m.is_usb3());
        println!("USB30_OVER_USB20 (3.0 cam @ 2.0): {}", m.is_usb3_over_usb2());
        println!("USB32 bit set:                    {}", m.has_flag(toupcam::sys::TOUPCAM_FLAG_USB32));
    }
}
