//! Eight built-in real-world hardware reference designs verified with SPICE + PCB routing + DRC.

pub struct HardwareTemplate {
    pub id: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
    pub spec: &'static str,
    pub fixed_spec: Option<&'static str>,
}

pub fn all_templates() -> &'static [HardwareTemplate] {
    &TEMPLATES
}

pub fn find_template(id: &str) -> Option<&'static HardwareTemplate> {
    TEMPLATES
        .iter()
        .find(|t| t.id.eq_ignore_ascii_case(id.trim()))
}

static TEMPLATES: [HardwareTemplate; 8] = [
    HardwareTemplate {
        id: "usb-ldo-3v3",
        category: "power",
        summary: "USB-C 5V to 3.3V LDO regulator with decoupling caps, amber status LED, and startup transient check",
        spec: r#"board "usb_ldo_3v3" size=(48mm, 30mm) layers=2 mask=emerald trace=0.30mm clearance=0.15mm {
  vbus = net("VBUS")
  v3v3 = net("V3V3")
  gnd  = net("GND")

  j1  = usb_c("J1", at=(6mm, 15mm), vbus=vbus, gnd=gnd)
  v1  = vsource("V1", pos=vbus, neg=gnd, dc=5.0, pulse=(0.0, 5.0, 4ms, 3.6ms))
  c1  = capacitor("C1", 0805, val=10u, at=(14mm, 9mm), a=vbus, b=gnd)
  u1  = ldo("U1", SOT223, vout_target=3.3, vin=vbus, vout=v3v3, gnd=gnd, at=(23mm, 15mm))
  c2  = capacitor("C2", 0805, val=10u, at=(33mm, 9mm), a=v3v3, b=gnd)
  r1  = resistor("R1", 0603, val=330, at=(33mm, 21mm), a=v3v3, b=n_led)
  d1  = led("D1", 0603, color=amber, vf=2.0, at=(41mm, 21mm), a=n_led, k=gnd)
  r2  = resistor("R2", 0805, val=100, at=(41mm, 10mm), a=v3v3, b=gnd)

  sim tran(dt=20us, stop=4ms)

  assert dc(V3V3) >= 3.25 && dc(V3V3) <= 3.35, "3.3V rail regulation"
  assert current("D1") >= 2mA && current("D1") <= 15mA, "LED drive current safe"
  assert power("R1") <= 80mW, "0603 LED resistor thermal margin"
  assert drc_errors() == 0 && unrouted() == 0, "Zero DRC and 100% routed"
}
"#,
        fixed_spec: None,
    },
    HardwareTemplate {
        id: "rc-lowpass-1khz",
        category: "analog-filter",
        summary: "Precision 1.59 kHz RC anti-aliasing filter with AC Bode sweep proving exact -3 dB cutoff",
        spec: r#"board "rc_lowpass_1khz" size=(40mm, 26mm) layers=2 mask=royal_blue trace=0.25mm {
  vin  = net("VIN")
  vout = net("VOUT")
  gnd  = net("GND")

  j1 = connector("J1", HDR2, pins=[vin, gnd], at=(6mm, 13mm))
  v1 = vsource("V1", pos=vin, neg=gnd, dc=0.0, ac=1.0, sine=(0.0, 1.0, 1kHz))
  r1 = resistor("R1", 0603, val=1k, at=(17mm, 13mm), a=vin, b=vout)
  c1 = capacitor("C1", 0805, val=100n, at=(27mm, 13mm), a=vout, b=gnd)
  j2 = connector("J2", HDR2, pins=[vout, gnd], at=(35mm, 13mm))

  sim ac(start=50Hz, stop=200kHz, points=90)
  sim tran(dt=10us, stop=3ms)

  assert cutoff_hz(VOUT) >= 1530 && cutoff_hz(VOUT) <= 1650, "f_c = 1/(2*pi*1k*100n) = 1591.5 Hz"
  assert drc_errors() == 0 && unrouted() == 0, "Clean 2-layer layout"
}
"#,
        fixed_spec: None,
    },
    HardwareTemplate {
        id: "buck-lc-filter",
        category: "power-pwm",
        summary: "Switched 5V PWM LC output stage demonstrating transient ripple filtering and current-density check",
        spec: r#"board "buck_lc_filter" size=(48mm, 28mm) layers=2 mask=matte_black trace=0.35mm {
  sw   = net("SW")
  vout = net("VOUT")
  gnd  = net("GND")

  j1 = connector("J1", HDR2, pins=[sw, gnd], at=(6mm, 14mm))
  v1 = vsource("V1", pos=sw, neg=gnd, dc=2.5, pulse=(0.0, 5.0, 50us, 25us))
  l1 = inductor("L1", 1206, val=2.2m, at=(18mm, 10mm), a=sw, b=vout)
  c1 = capacitor("C1", 0805, val=4.7u, at=(30mm, 10mm), a=vout, b=gnd)
  r1 = resistor("R1", 1206, val=68, at=(30mm, 20mm), a=vout, b=gnd)
  d1 = led("D1", 0603, color=emerald, vf=2.1, at=(41mm, 18mm), a=n_led, k=gnd)
  r2 = resistor("R2", 0603, val=470, at=(41mm, 10mm), a=vout, b=n_led)

  sim tran(dt=5us, stop=6ms)

  assert vmax(VOUT) >= 2.2 && vmax(VOUT) <= 3.2, "Filtered DC rail in expected band"
  assert vpp(VOUT) <= 0.30, "Output switching ripple bounded"
  assert drc_errors() == 0 && unrouted() == 0, "Zero DRC"
}
"#,
        fixed_spec: None,
    },
    HardwareTemplate {
        id: "led-overcurrent-bug",
        category: "thermal-drc",
        summary: "Intentional 0603 resistor overload caught by SPICE-coupled IPC-2221 thermal DRC & assert",
        spec: r#"board "led_overcurrent_bug" size=(36mm, 24mm) layers=2 mask=cherry_red trace=0.25mm {
  vbus = net("VBUS")
  gnd  = net("GND")

  j1 = connector("J1", HDR2, pins=[vbus, gnd], at=(6mm, 12mm))
  v1 = vsource("V1", pos=vbus, neg=gnd, dc=5.0)
  r1 = resistor("R1", 0603, val=47, at=(17mm, 12mm), a=vbus, b=n_led)
  d1 = led("D1", 0603, color=red, vf=2.0, at=(28mm, 12mm), a=n_led, k=gnd)

  assert current("D1") <= 20mA, "LED current exceeds 20mA max"
  assert power("R1") <= 100mW, "0603 resistor exceeds 100mW rating"
  assert drc_errors() == 0, "Thermal package DRC must fail on overload"
}
"#,
        fixed_spec: Some(
            r#"board "led_overcurrent_fixed" size=(36mm, 24mm) layers=2 mask=emerald trace=0.25mm {
  vbus = net("VBUS")
  gnd  = net("GND")

  j1 = connector("J1", HDR2, pins=[vbus, gnd], at=(6mm, 12mm))
  v1 = vsource("V1", pos=vbus, neg=gnd, dc=5.0)
  r1 = resistor("R1", 0603, val=330, at=(17mm, 12mm), a=vbus, b=n_led)
  d1 = led("D1", 0603, color=red, vf=2.0, at=(28mm, 12mm), a=n_led, k=gnd)

  assert current("D1") <= 20mA, "LED current safe (~9 mA)"
  assert power("R1") <= 100mW, "0603 resistor power safe (~27 mW)"
  assert drc_errors() == 0 && unrouted() == 0, "Clean DRC and 100% routed"
}
"#,
        ),
    },
    HardwareTemplate {
        id: "opamp-noninverting-2x",
        category: "analog-amp",
        summary: "Non-inverting 2.0x sensor gain stage on SOIC-8 verifying closed-loop gain Vout = 2.50V",
        spec: r#"board "opamp_gain_2x" size=(48mm, 30mm) layers=2 mask=emerald trace=0.25mm {
  vcc  = net("VCC")
  vin  = net("VIN")
  vfb  = net("VFB")
  vout = net("VOUT")
  gnd  = net("GND")

  v_sup = vsource("V_SUP", pos=vcc, neg=gnd, dc=5.0)
  v_in  = vsource("V_IN", pos=vin, neg=gnd, dc=1.25, sine=(1.25, 0.5, 500Hz))
  u1    = opamp("U1", SOIC8, inp=vin, inn=vfb, out=vout, vcc=vcc, vee=gnd, at=(22mm, 15mm))
  rf    = resistor("RF", 0603, val=10k, at=(35mm, 10mm), a=vout, b=vfb)
  rg    = resistor("RG", 0603, val=10k, at=(35mm, 20mm), a=vfb, b=gnd)
  rl    = resistor("RL", 0603, val=2k, at=(10mm, 15mm), a=vout, b=gnd)

  sim tran(dt=20us, stop=4ms)

  assert dc(VOUT) >= 2.45 && dc(VOUT) <= 2.55, "2x non-inverting gain = 2.50V"
  assert vpp(VOUT) >= 1.90 && vpp(VOUT) <= 2.10, "AC peak-to-peak doubled to 2.0Vpp"
  assert drc_errors() == 0 && unrouted() == 0, "Zero DRC"
}
"#,
        fixed_spec: None,
    },
    HardwareTemplate {
        id: "mosfet-lowside-pwm",
        category: "power-switch",
        summary: "N-MOSFET SOT-23 low-side load switch driving an indicator load with gate pull-down",
        spec: r#"board "mosfet_lowside_pwm" size=(44mm, 28mm) layers=2 mask=matte_black trace=0.30mm {
  vcc   = net("VCC")
  gate  = net("GATE")
  drain = net("DRAIN")
  gnd   = net("GND")

  j1 = connector("J1", HDR4, pins=[vcc, gate, drain, gnd], at=(6mm, 14mm))
  v1 = vsource("V1", pos=vcc, neg=gnd, dc=5.0)
  vg = vsource("VG", pos=gate, neg=gnd, dc=5.0, pulse=(0.0, 5.0, 1ms, 500us))
  rg = resistor("RG", 0603, val=10k, at=(15mm, 20mm), a=gate, b=gnd)
  q1 = mosfet_n("Q1", SOT23, d=drain, g=gate, s=gnd, vth=1.5, kp=0.8, at=(24mm, 16mm))
  rl = resistor("RL", 0805, val=220, at=(34mm, 10mm), a=vcc, b=drain)
  d1 = led("D1", 0603, color=blue, vf=2.8, at=(34mm, 20mm), a=vcc, k=n_ind)
  r2 = resistor("R2", 0603, val=330, at=(24mm, 8mm), a=n_ind, b=drain)

  sim tran(dt=10us, stop=3ms)

  assert dc(DRAIN) <= 0.35, "NMOS pulls drain low when Vgs=5V"
  assert vmax(DRAIN) >= 4.5, "Drain rises near 5V when MOSFET turns off"
  assert drc_errors() == 0 && unrouted() == 0, "Zero DRC"
}
"#,
        fixed_spec: None,
    },
    HardwareTemplate {
        id: "rf-4layer-pi-filter",
        category: "rf-4layer",
        summary: "4-layer (F.Cu/In1.Cu GND/In2.Cu PWR/B.Cu) RF RC pi-filter macro with AC sweep and Touchstone .s2p",
        spec: r#"board "rf_4layer_pi_filter" size=(44mm, 26mm) layers=4 mask=matte_black trace=0.25mm {
  vin  = net("VIN")
  vout = net("VOUT")
  gnd  = net("GND")

  j1  = connector("J1", HDR2, pins=[vin, gnd], at=(6mm, 13mm))
  v1  = vsource("V1", pos=vin, neg=gnd, dc=0.0, ac=1.0)
  pi1 = rc_pi_filter("PI1", in=vin, out=vout, gnd=gnd, r=100, c1=100n, c2=100n, at=(22mm, 12mm))
  rld = resistor("RL", 0603, val=1k, at=(32mm, 12mm), a=vout, b=gnd)
  j2  = connector("J2", HDR2, pins=[vout, gnd], at=(38mm, 13mm))

  sim ac(start=100, stop=1Meg, points=80)

  assert cutoff_hz(VOUT) >= 14000 && cutoff_hz(VOUT) <= 20000, "Pi-filter -3dB corner around 17.5 kHz"
  assert drc_errors() == 0 && unrouted() == 0, "Zero DRC on 4-layer stackup"
}
"#,
        fixed_spec: None,
    },
    HardwareTemplate {
        id: "bjt-zener-regulator",
        category: "power-analog",
        summary: "Discrete 5.1V Zener + NPN BJT emitter-follower series regulator with IPC-2141 Z0 impedance verification",
        spec: r#"board "bjt_zener_regulator" size=(48mm, 30mm) layers=2 mask=emerald trace=0.35mm {
  vin   = net("VIN")
  vref  = net("VREF")
  vout  = net("VOUT")
  gnd   = net("GND")

  j1 = connector("J1", HDR2, pins=[vin, gnd], at=(6mm, 15mm))
  v1 = vsource("V1", pos=vin, neg=gnd, dc=9.0, sine=(9.0, 0.5, 500Hz))
  rb = resistor("RB", 0805, val=470, at=(16mm, 10mm), a=vin, b=vref)
  dz = zener("DZ1", 0805, vz=5.1, at=(16mm, 20mm), a=gnd, k=vref)
  q1 = npn("Q1", SOT23, b=vref, e=vout, c=vin, beta=120, at=(28mm, 15mm))
  c1 = capacitor("C1", 0805, val=1u, at=(38mm, 10mm), a=vout, b=gnd)
  rl = resistor("RL", 1206, val=470, at=(38mm, 20mm), a=vout, b=gnd)

  sim tran(dt=20us, stop=4ms)

  assert dc(VREF) >= 4.95 && dc(VREF) <= 5.35, "5.1V Zener reference holds tight"
  assert dc(VOUT) >= 4.10 && dc(VOUT) <= 4.75, "NPN emitter follower regulates Vz - Vbe"
  assert vpp(VOUT) <= 0.15, "Line ripple rejected by Zener + BJT stage"
  assert z0_ohm() >= 80 && z0_ohm() <= 145, "IPC-2141 2-layer microstrip Z0 in expected band"
  assert drc_errors() == 0 && unrouted() == 0, "Zero DRC and 100% routed"
}
"#,
        fixed_spec: None,
    },
];
