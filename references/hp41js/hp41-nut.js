/* hp41-nut.js - a from-scratch JavaScript HP Nut processor + Coconut LCD driver,
 * the heart of the HP-41C. Ported behaviour-for-behaviour from Eric Smith's
 * nonpareil (proc_nut.c, digit_ops.c, coconut_lcd.c; GPL-3.0). We own a
 * pausable / instruction-steppable loop so the shared emulators.org debugger
 * can drive the Nut. No upstream runtime, no wasm - plain objects, so every
 * nibble of state is directly visible and writable.
 *
 * Exposes window.HP41Nut(romWords) -> a machine object:
 *   reset(), step()  (= one instruction), executeCycle(),
 *   press(hwKey), release(hwKey), segments()  (12 x segment bitmap),
 *   plus the live register file / RAM for the debugger plug-in.
 *
 * The Nut is a 56-bit serial BCD CPU: registers A/B/C/M/N are 14 nibbles,
 * addressed a FIELD at a time; ROM is 10-bit words in pages of 4096. The
 * Coconut LCD driver holds three 12-digit registers whose per-digit code
 * (c<<6 | (b&3)<<4 | a) indexes a 14-segment character generator.
 */
(function () {
  var WSIZE = 14, SSIZE = 14, EXPSIZE = 3, STACK_DEPTH = 4, DIGITS = 12;
  var PFADDR_LCD = 0xfd, PFADDR_HALFNUT = 0x10;

  // instruction states
  var I_NORMAL = 0, I_LONGBR = 1, I_CXISA = 2, I_LDI = 3, I_SELPF = 4;
  // keyboard states
  var KB_IDLE = 0, KB_PRESSED = 1, KB_RELEASED = 2, KB_WAIT_CHK = 3, KB_WAIT_CYC = 4;
  var KBD_RELEASE_DEBOUNCE_CYCLES = 32;

  // map from high opcode bits (op>>6) to register/flag index
  var tmap = [3, 4, 5, 10, 8, 6, 11, -1, 2, 9, 7, 13, 1, 12, 0, -1];
  // map from register index to high opcode bits (for building the op table)
  var itmap = [0xe, 0xc, 0x8, 0x0, 0x1, 0x2, 0x5, 0xa, 0x4, 0x9, 0x3, 0x6, 0xd, 0xb];

  // 14-segment character generator: glyph + segment bitmap per display code.
  // Bit k = segment (a..n) for k=0..13; punctuation/annunciator added at render.
  var CG_GLYPH = "@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]?_ !\"#$%&'()*+?-?/0123456789?;<=>??abcde???????????????????????????abcdefghijklmnopqrstuvwxyz{?)??";
  var CG_SEG = [443,247,911,57,783,249,241,189,246,777,30,5232,56,3126,6198,63,243,4159,4339,237,769,62,9264,12342,15360,3584,9225,57,6144,15,9219,8,0,768,288,974,1005,15588,15373,256,5120,10240,16320,960,5312,192,10432,9216,9279,6,219,207,230,2189,253,7,255,239,16383,8256,9224,200,6152,675,240,4188,252,216,222,88,1,257,8449,12545,12609,12737,8578,9416,10249,9736,12480,12296,13385,704,4832,8400,1,51,8449,12545,12609,12737,8578,9416,14336,9736,257,4188,252,216,222,88,1664,4236,244,16,12,4336,48,708,196,220,2160,6240,208,4232,4544,28,8208,8208,8896,4108,8264,5248,13320,10304,10249,240];
  // punctuation / annunciator segment bits (bit indices beyond the 14 char segs)
  var SEG_PERIOD = 1 << 14, SEG_COMMA = (1 << 14) | (1 << 15), SEG_COLON = (1 << 14) | (1 << 16), SEG_ANN = 1 << 17;

  window.HP41Nut = function (romWords) {
    var M = {};

    // ---- ROM: flat word space (pages 0-2 populated; single bank) ----
    var ROM = new Uint16Array(0x10000);
    if (romWords) ROM.set(romWords.subarray ? romWords.subarray(0, Math.min(0x10000, romWords.length)) : romWords);
    M.rom = ROM;

    // ---- register file ----
    function nibs() { return new Uint8Array(WSIZE); }
    M.a = nibs(); M.b = nibs(); M.c = nibs(); M.m = nibs(); M.n = nibs();
    M.g = new Uint8Array(2);
    M.p = 0; M.q = 0; M.qsel = false;
    M.fo = 0;
    M.decimal = false;
    M.carry = 0; M.prevCarry = 0;
    M.s = new Uint8Array(SSIZE);
    M.pc = 0; M.prevpc = 0;
    M.stack = new Uint16Array(STACK_DEPTH);
    M.cxisaAddr = 0; M.firstWord = 0;
    M.instState = I_NORMAL;
    M.awake = true;
    M.keyDown = false; M.kbState = KB_IDLE; M.kbDebounce = 0; M.keyBuf = 0;
    M.ramAddr = 0; M.pfAddr = 0;
    M.selpf = 0;
    M.activeBank = new Uint8Array(16);
    M.cycleCount = 0;

    // ---- RAM: 1024 registers of 14 nibbles; only some addresses exist ----
    M.ramExists = new Uint8Array(1024);
    M.ram = new Array(1024);
    function createRam(base, size) { for (var i = 0; i < size; i++) { M.ramExists[base + i] = 1; M.ram[base + i] = nibs(); } }
    // HP-41C fitted RAM (from nonpareil ncd/41c): status block + 4 memory chips
    createRam(0x000, 0x10);
    createRam(0x0c0, 0x10); createRam(0x0d0, 0x10); createRam(0x0e0, 0x10); createRam(0x0f0, 0x10);

    // ---- Coconut LCD driver state ----
    var D = { a: new Uint8Array(DIGITS), b: new Uint8Array(DIGITS), c: new Uint8Array(DIGITS), ann: 0, enable: false, count: 0 };
    M.display = D;
    M.displayEnable = false;         // slaved copy on the CPU side
    M.memHook = null;                // optional (reg, access:'r'|'w') debugger RAM-access hook
    var segBuf = new Int32Array(DIGITS);

    // ======================= digit / field ALU =========================
    function digitAddSub(sub, x, y) {
      var carry = M.carry;
      carry ^= sub ? 1 : 0;
      if (sub) y ^= 0xf;
      var s = x + y + carry;
      carry = s > 0xf ? 1 : 0;
      if (M.decimal) {
        if (sub) { if (!carry) s += 10; }
        else { if (s > 9) carry = 1; if (carry) s += 6; }
      }
      carry ^= sub ? 1 : 0;
      M.carry = carry;
      return s & 0xf;
    }
    function regZero(d, first, last) { for (var i = first; i <= last; i++) d[i] = 0; }
    function regCopy(d, s, first, last) { for (var i = first; i <= last; i++) d[i] = s[i]; }
    function regExch(d, s, first, last) { for (var i = first; i <= last; i++) { var t = d[i]; d[i] = s[i]; s[i] = t; } }
    function regAdd(d, s1, s2, first, last) { for (var i = first; i <= last; i++) { var v = s2 ? s2[i] : 0; d[i] = digitAddSub(false, s1[i], v); } }
    function regSub(d, s1, s2, first, last) { for (var i = first; i <= last; i++) { var a1 = s1 ? s1[i] : 0, a2 = s2 ? s2[i] : 0; var v = digitAddSub(true, a1, a2); if (d) d[i] = v; } }
    function regTestNonequal(s1, s2, first, last) { var c = 0; for (var i = first; i <= last; i++) { var v = s2 ? s2[i] : 0; if (s1[i] !== v) c = 1; } M.carry = c; }
    function regSR(r, first, last) { for (var i = first; i <= last; i++) r[i] = (i === last) ? 0 : r[i + 1]; }
    function regSL(r, first, last) { for (var i = last; i >= first; i--) r[i] = (i === first) ? 0 : r[i - 1]; }

    function ptGet() { return M.qsel ? M.q : M.p; }
    function ptSet(v) { if (M.qsel) M.q = v; else M.p = v; }
    function getUcode(addr) { return ROM[addr & 0xffff] | 0; }

    // ======================= chip events ==============================
    function chipEvent(ev, arg1) {
      // Nut CPU chip
      if (ev === 'cycle') kbdScannerCycle();
      else if (ev === 'sleep') kbdScannerSleep();
      else if (ev === 'display_state') M.displayEnable = !!arg1;
      // Coconut LCD chip
      if (ev === 'reset') displayReset();
      else if (ev === 'cycle') displayCycle();
      else if (ev === 'sleep') displaySleep();
      else if (ev === 'wake') displayWake();
    }

    // ======================= stack ====================================
    function pop() { var r = M.stack[0]; for (var i = 0; i < STACK_DEPTH - 1; i++) M.stack[i] = M.stack[i + 1]; M.stack[STACK_DEPTH - 1] = 0; return r; }
    function push(x) { for (var i = STACK_DEPTH - 1; i > 0; i--) M.stack[i] = M.stack[i - 1]; M.stack[0] = x & 0xffff; }

    // ======================= status bits ==============================
    function getSBits(first, count) { var mask = 1, r = 0; for (var i = first; i < first + count; i++) { if (M.s[i]) r += mask; mask <<= 1; } return r; }
    function setSBits(first, count, a) { var mask = 1; for (var i = first; i < first + count; i++) { M.s[i] = (a & mask) ? 1 : 0; mask <<= 1; } }

    // ======================= opcode handlers ==========================
    function opArith(op) {
      var o = op >> 5, field = (op >> 2) & 7, first, last, pt = ptGet();
      switch (field) {
        case 0: first = pt; last = pt; break;
        case 1: first = 0; last = EXPSIZE - 1; break;
        case 2: first = 0; last = pt; break;
        case 3: first = 0; last = WSIZE - 1; break;
        case 4: first = M.p; last = M.q; if (first > last) last = WSIZE - 1; break;
        case 5: first = EXPSIZE - 1; last = EXPSIZE - 1; break;
        case 6: first = EXPSIZE; last = WSIZE - 2; break;
        case 7: first = WSIZE - 1; last = WSIZE - 1; break;
      }
      var a = M.a, b = M.b, c = M.c;
      switch (o) {
        case 0x00: regZero(a, first, last); break;
        case 0x01: regZero(b, first, last); break;
        case 0x02: regZero(c, first, last); break;
        case 0x03: regExch(a, b, first, last); break;
        case 0x04: regCopy(b, a, first, last); break;
        case 0x05: regExch(a, c, first, last); break;
        case 0x06: regCopy(c, b, first, last); break;
        case 0x07: regExch(b, c, first, last); break;
        case 0x08: regCopy(a, c, first, last); break;
        case 0x09: regAdd(a, a, b, first, last); break;
        case 0x0a: regAdd(a, a, c, first, last); break;
        case 0x0b: M.carry = 1; regAdd(a, a, null, first, last); break;
        case 0x0c: regSub(a, a, b, first, last); break;
        case 0x0d: M.carry = 1; regSub(a, a, null, first, last); break;
        case 0x0e: regSub(a, a, c, first, last); break;
        case 0x0f: regAdd(c, c, c, first, last); break;
        case 0x10: regAdd(c, a, c, first, last); break;
        case 0x11: M.carry = 1; regAdd(c, c, null, first, last); break;
        case 0x12: regSub(c, a, c, first, last); break;
        case 0x13: M.carry = 1; regSub(c, c, null, first, last); break;
        case 0x14: regSub(c, null, c, first, last); break;
        case 0x15: M.carry = 1; regSub(c, null, c, first, last); break;
        case 0x16: regTestNonequal(b, null, first, last); break;
        case 0x17: regTestNonequal(c, null, first, last); break;
        case 0x18: regSub(null, a, c, first, last); break;
        case 0x19: regSub(null, a, b, first, last); break;
        case 0x1a: regTestNonequal(a, null, first, last); break;
        case 0x1b: regTestNonequal(a, c, first, last); break;
        case 0x1c: regSR(a, first, last); break;
        case 0x1d: regSR(b, first, last); break;
        case 0x1e: regSR(c, first, last); break;
        case 0x1f: regSL(a, first, last); break;
      }
    }

    function opShortBranch(op) {
      var offset = (op >> 3) & 0x3f;
      if (op & 0x200) offset -= 64;
      if (((op >> 2) & 1) === M.prevCarry) M.pc = (M.pc + offset - 1) & 0xffff;
    }
    function opLongBranch(op) { M.instState = I_LONGBR; M.firstWord = op; M.carry = M.prevCarry; }
    function opLongBranchWord2(op) {
      M.instState = I_NORMAL;
      var target = (M.firstWord >> 2) | ((op & 0x3fc) << 6);
      if ((op & 1) === M.prevCarry) {
        if (op & 2) M.pc = target & 0xffff;
        else { push(M.pc); M.pc = target & 0xffff; if (getUcode(M.pc) === 0) M.pc = pop(); }
      }
    }
    function opGotoC() { M.pc = ((M.c[6] << 12) | (M.c[5] << 8) | (M.c[4] << 4) | M.c[3]) & 0xffff; }

    function selectBank() { /* single-bank 41C: bank switching is a no-op */ }
    function opEnbank() { selectBank(); }

    function opReturn() { M.pc = pop(); }
    function opReturnIfCarry() { if (M.prevCarry) M.pc = pop(); }
    function opReturnIfNoCarry() { if (!M.prevCarry) M.pc = pop(); }
    function opPop() { pop(); }
    function opPopC() { var a = pop(); M.c[6] = (a >> 12) & 0xf; M.c[5] = (a >> 8) & 0xf; M.c[4] = (a >> 4) & 0xf; M.c[3] = a & 0xf; }
    function opPushC() { push((M.c[6] << 12) | (M.c[5] << 8) | (M.c[4] << 4) | M.c[3]); }

    function opCtoM() { regCopy(M.m, M.c, 0, WSIZE - 1); }
    function opMtoC() { regCopy(M.c, M.m, 0, WSIZE - 1); }
    function opCexchM() { regExch(M.c, M.m, 0, WSIZE - 1); }
    function opCtoN() { regCopy(M.n, M.c, 0, WSIZE - 1); }
    function opNtoC() { regCopy(M.c, M.n, 0, WSIZE - 1); }
    function opCexchN() { regExch(M.c, M.n, 0, WSIZE - 1); }

    // ---- RAM / peripheral I/O ----
    function opCtoDadd() { M.ramAddr = ((M.c[2] << 8) | (M.c[1] << 4) | M.c[0]) & 0x3ff; }
    function opCtoPfad() { M.pfAddr = ((M.c[1] << 4) | M.c[0]) & 0xff; }
    function pfRead(n) { if (M.pfAddr === PFADDR_LCD) { coconutRdN(n); return true; } if (M.pfAddr === PFADDR_HALFNUT) return true; return false; }
    function pfWriteN(n) { if (M.pfAddr === PFADDR_LCD) { coconutWrN(n); return true; } if (M.pfAddr === PFADDR_HALFNUT) return true; return false; }
    function pfWr() { if (M.pfAddr === PFADDR_LCD) { coconutWr(); return true; } if (M.pfAddr === PFADDR_HALFNUT) return true; return false; }

    function opReadRegN(op) {
      for (var i = 0; i < WSIZE; i++) M.c[i] = 0;
      if ((op >> 6) !== 0) M.ramAddr = (M.ramAddr & ~0x0f) | (op >> 6);
      var ra = M.ramAddr;
      var isRam = M.ramExists[ra];
      var isPf = pfRead(op >> 6);
      if (isRam) { var r = M.ram[ra]; for (var j = 0; j < WSIZE; j++) M.c[j] = r[j]; if (M.memHook) M.memHook(ra, 'r'); }
    }
    function opWriteRegN(op) {
      M.ramAddr = (M.ramAddr & ~0x0f) | (op >> 6);
      var ra = M.ramAddr;
      var isRam = M.ramExists[ra];
      pfWriteN(op >> 6);
      if (isRam) { var r = M.ram[ra]; for (var j = 0; j < WSIZE; j++) r[j] = M.c[j]; if (M.memHook) M.memHook(ra, 'w'); }
    }
    function opCtoData() {
      var ra = M.ramAddr;
      var isRam = M.ramExists[ra];
      pfWr();
      if (isRam) { var r = M.ram[ra]; for (var j = 0; j < WSIZE; j++) r[j] = M.c[j]; if (M.memHook) M.memHook(ra, 'w'); }
    }
    function opTestExtFlag(op) { M.carry = 0; }  // no external peripherals fitted

    function opSelpf(op) { M.selpf = op >> 6; M.instState = I_SELPF; }
    function opSmartPeriph(op) { var flag = 0; if ((op & 0x03f) === 0x003) M.carry = flag; if (op & 1) M.instState = I_NORMAL; }

    // ---- status flags ----
    function opSetS(op) { M.s[tmap[op >> 6]] = 1; }
    function opClrS(op) { M.s[tmap[op >> 6]] = 0; }
    function opTestS(op) { M.carry = M.s[tmap[op >> 6]]; }
    function opClearAllS() { setSBits(0, 8, 0); }
    function opCtoS() { setSBits(0, 4, M.c[0]); setSBits(4, 4, M.c[1]); }
    function opStoC() { M.c[0] = getSBits(0, 4); M.c[1] = getSBits(4, 4); }
    function opCexchS() { var t = getSBits(0, 4); setSBits(0, 4, M.c[0]); M.c[0] = t; t = getSBits(4, 4); setSBits(4, 4, M.c[1]); M.c[1] = t; }
    function opSbToF() { M.fo = getSBits(0, 8); }
    function opFtoSb() { setSBits(0, 8, M.fo); }
    function opFexchSb() { var t = getSBits(0, 8); setSBits(0, 8, M.fo); M.fo = t; }

    // ---- pointers ----
    function opDecPt() { var v = ptGet() - 1; if (v < 0 || v >= WSIZE) v = WSIZE - 1; ptSet(v); }
    function opIncPt() { var v = ptGet() + 1; if (v >= WSIZE) v = 0; ptSet(v); }
    function opSetPt(op) { ptSet(tmap[op >> 6]); }
    function opTestPt(op) { M.carry = (ptGet() === tmap[op >> 6]) ? 1 : 0; }
    function opSelP() { M.qsel = false; }
    function opSelQ() { M.qsel = true; }
    function opTestPq() { if (M.p === M.q) M.carry = 1; }
    function opLc(op) { var pv = ptGet(); M.c[pv] = op >> 6; pv -= 1; if (pv < 0) pv = WSIZE - 1; ptSet(pv); }
    function opCtoG() { var i = ptGet(); if (i < WSIZE - 1) { M.g[0] = M.c[i]; M.g[1] = M.c[i + 1]; } else { M.g[0] = M.c[0]; M.g[1] = M.c[WSIZE - 1]; } }
    function opGtoC() { var i = ptGet(); if (i < WSIZE - 1) { M.c[i] = M.g[0]; M.c[i + 1] = M.g[1]; } else { M.c[0] = M.g[0]; M.c[WSIZE - 1] = M.g[1]; } }
    function opCexchG() { var i = ptGet(), t; if (i < WSIZE - 1) { t = M.g[0]; M.g[0] = M.c[i]; M.c[i] = t; t = M.g[1]; M.g[1] = M.c[i + 1]; M.c[i + 1] = t; } else { t = M.g[0]; M.g[0] = M.c[0]; M.c[0] = t; t = M.g[1]; M.g[1] = M.c[WSIZE - 1]; M.c[WSIZE - 1] = t; } }

    // ---- keyboard ----
    function opKeysToRomAddr() { M.pc = (M.pc & 0xff00) | M.keyBuf; }
    function opKeysToC() { M.c[4] = M.keyBuf >> 4; M.c[3] = M.keyBuf & 0x0f; }
    function opTestKb() {
      M.carry = ((M.kbState === KB_PRESSED) || (M.kbState === KB_RELEASED)) ? 1 : 0;
      if (M.kbState === KB_WAIT_CHK) { M.kbState = KB_WAIT_CYC; M.kbDebounce = KBD_RELEASE_DEBOUNCE_CYCLES; }
    }
    function opResetKb() { if (M.kbState === KB_RELEASED) M.kbState = KB_WAIT_CHK; }
    function kbdScannerCycle() { if ((M.kbState === KB_WAIT_CYC) && (--M.kbDebounce === 0)) { if (M.keyDown) { M.kbState = KB_PRESSED; M.awake = true; } else M.kbState = KB_IDLE; } }
    function kbdScannerSleep() { if (M.kbState === KB_PRESSED) M.awake = true; if (M.kbState === KB_WAIT_CYC) { if (M.keyDown) { M.kbState = KB_PRESSED; M.awake = true; } else M.kbState = KB_IDLE; } }

    // ---- misc ----
    function opNop() {}
    function opSetHex() { M.decimal = false; }
    function opSetDec() { M.decimal = true; }
    function opRomToC() { M.cxisaAddr = ((M.c[6] << 12) | (M.c[5] << 8) | (M.c[4] << 4) | M.c[3]) & 0xffff; M.instState = I_CXISA; }
    function opRomToCCycle2(op) { M.c[2] = op >> 8; M.c[1] = (op >> 4) & 0x0f; M.c[0] = op & 0x0f; M.instState = I_NORMAL; }
    function opWriteMldl() { /* writeable program memory only; no-op on 41C */ }
    function opClearAbc() { regZero(M.a, 0, WSIZE - 1); regZero(M.b, 0, WSIZE - 1); regZero(M.c, 0, WSIZE - 1); }
    function opLdi() { M.instState = I_LDI; }
    function opLdiCycle2(op) { M.c[2] = op >> 8; M.c[1] = (op >> 4) & 0x0f; M.c[0] = op & 0x0f; M.instState = I_NORMAL; }
    function opOr() { for (var i = 0; i < WSIZE; i++) M.c[i] |= M.a[i]; }
    function opAnd() { for (var i = 0; i < WSIZE; i++) M.c[i] &= M.a[i]; }
    function opRcr(op) { var j = tmap[op >> 6], t = nibs(); for (var i = 0; i < WSIZE; i++) { t[i] = M.c[j++]; if (j >= WSIZE) j = 0; } for (i = 0; i < WSIZE; i++) M.c[i] = t[i]; }
    function opLld() { M.carry = 0; }
    function opPowoff() { for (var i = 0; i < 16; i++) M.activeBank[i] = 0; M.awake = false; M.pc = 0; chipEvent('sleep', 0); }

    function badOp() { /* illegal opcode - ignore, like a NOP with no effect */ }

    // ---- Coconut display ops ----
    function coconutSetDisplayState(st) { D.enable = st; chipEvent('display_state', st ? 1 : 0); }
    function opDisplayOff() { coconutSetDisplayState(false); D.count = 2; }
    function opDisplayToggle() { coconutSetDisplayState(!D.enable); D.count = 0; }
    function opDisplayComp() {}

    // ======================= build op table ==========================
    var opFcn = new Array(1024);
    (function initOps() {
      var i;
      for (i = 0; i < 1024; i += 4) { opFcn[i] = badOp; opFcn[i + 1] = opLongBranch; opFcn[i + 2] = opArith; opFcn[i + 3] = opShortBranch; }
      opFcn[0x000] = opNop;
      opFcn[0x040] = opWriteMldl;
      for (i = 0; i < 4; i++) opFcn[0x100 + i * 0x040] = opEnbank;
      for (i = 0; i < WSIZE; i++) {
        opFcn[0x004 + (itmap[i] << 6)] = opClrS;
        opFcn[0x008 + (itmap[i] << 6)] = opSetS;
        opFcn[0x00c + (itmap[i] << 6)] = opTestS;
        opFcn[0x014 + (itmap[i] << 6)] = opTestPt;
        opFcn[0x01c + (itmap[i] << 6)] = opSetPt;
        opFcn[0x02c + (itmap[i] << 6)] = opTestExtFlag;
        opFcn[0x03c + (itmap[i] << 6)] = opRcr;
      }
      opFcn[0x3c4] = opClearAllS; opFcn[0x3c8] = opResetKb; opFcn[0x3cc] = opTestKb;
      opFcn[0x3d4] = opDecPt; opFcn[0x3dc] = opIncPt;
      for (i = 0; i < 16; i++) { opFcn[0x010 + (i << 6)] = opLc; opFcn[0x024 + (i << 6)] = opSelpf; opFcn[0x028 + (i << 6)] = opWriteRegN; opFcn[0x038 + (i << 6)] = opReadRegN; }
      opFcn[0x058] = opCtoG; opFcn[0x098] = opGtoC; opFcn[0x0d8] = opCexchG;
      opFcn[0x158] = opCtoM; opFcn[0x198] = opMtoC; opFcn[0x1d8] = opCexchM;
      opFcn[0x258] = opSbToF; opFcn[0x298] = opFtoSb; opFcn[0x2d8] = opFexchSb;
      opFcn[0x358] = opCtoS; opFcn[0x398] = opStoC; opFcn[0x3d8] = opCexchS;
      opFcn[0x020] = opPop; opFcn[0x060] = opPowoff; opFcn[0x0a0] = opSelP; opFcn[0x0e0] = opSelQ;
      opFcn[0x120] = opTestPq; opFcn[0x160] = opLld; opFcn[0x1a0] = opClearAbc; opFcn[0x1e0] = opGotoC;
      opFcn[0x220] = opKeysToC; opFcn[0x260] = opSetHex; opFcn[0x2a0] = opSetDec;
      opFcn[0x360] = opReturnIfCarry; opFcn[0x3a0] = opReturnIfNoCarry; opFcn[0x3e0] = opReturn;
      opFcn[0x070] = opCtoN; opFcn[0x0b0] = opNtoC; opFcn[0x0f0] = opCexchN; opFcn[0x130] = opLdi;
      opFcn[0x170] = opPushC; opFcn[0x1b0] = opPopC; opFcn[0x230] = opKeysToRomAddr;
      opFcn[0x270] = opCtoDadd; opFcn[0x2f0] = opCtoData; opFcn[0x330] = opRomToC;
      opFcn[0x370] = opOr; opFcn[0x3b0] = opAnd; opFcn[0x3f0] = opCtoPfad;
      // Coconut LCD ops
      opFcn[0x2e0] = opDisplayOff; opFcn[0x320] = opDisplayToggle; opFcn[0x3fc] = opDisplayComp;
    })();
    M.opFcn = opFcn;

    // ======================= Coconut LCD I/O ==========================
    var A = 1, B = 2, C = 4, AB = 3, ABC = 7, LEFT = DIGITS - 1, RIGHT = 0;
    function lcdRot(reg, dir) { var i, t; if (dir === LEFT) { t = reg[LEFT]; for (i = LEFT; i > RIGHT; i--) reg[i] = reg[i - 1]; reg[RIGHT] = t; } else { t = reg[0]; for (i = RIGHT; i < LEFT; i++) reg[i] = reg[i + 1]; reg[LEFT] = t; } }
    function lcdRdReg(regsel, chars, dir) { var i, j = 0; for (i = 0; i < chars; i++) { if (regsel & A) { M.c[j++] = D.a[dir]; lcdRot(D.a, dir); } if (regsel & B) { M.c[j++] = D.b[dir]; lcdRot(D.b, dir); } if (regsel & C) { M.c[j++] = D.c[dir]; lcdRot(D.c, dir); } } }
    function lcdWrReg(regsel, chars, dir) { var i, j = 0; for (i = 0; i < chars; i++) { if (regsel & A) { lcdRot(D.a, LEFT - dir); D.a[dir] = M.c[j++]; } if (regsel & B) { lcdRot(D.b, LEFT - dir); D.b[dir] = M.c[j++]; } if (regsel & C) { lcdRot(D.c, LEFT - dir); D.c[dir] = M.c[j++] & 1; } } }
    function lcdRdAnn() { M.c[2] = D.ann >> 8; M.c[1] = (D.ann >> 4) & 0x0f; M.c[0] = D.ann & 0x0f; }
    function lcdWrAnn() { D.ann = ((M.c[2] << 8) | (M.c[1] << 4) | M.c[0]) & 0xfff; }
    function coconutRdN(n) {
      switch (n) {
        case 0x0: lcdRdReg(A, 12, LEFT); break; case 0x1: lcdRdReg(B, 12, LEFT); break; case 0x2: lcdRdReg(C, 12, LEFT); break;
        case 0x3: lcdRdReg(AB, 6, LEFT); break; case 0x4: lcdRdReg(ABC, 4, LEFT); break; case 0x5: lcdRdAnn(); break;
        case 0x6: lcdRdReg(C, 1, LEFT); break; case 0x7: lcdRdReg(A, 1, RIGHT); break; case 0x8: lcdRdReg(B, 1, RIGHT); break;
        case 0x9: lcdRdReg(C, 1, RIGHT); break; case 0xa: lcdRdReg(A, 1, LEFT); break; case 0xb: lcdRdReg(B, 1, LEFT); break;
        case 0xc: lcdRdReg(AB, 1, RIGHT); break; case 0xd: lcdRdReg(AB, 1, LEFT); break; case 0xe: lcdRdReg(ABC, 1, RIGHT); break; case 0xf: lcdRdReg(ABC, 1, LEFT); break;
      }
    }
    function coconutWrN(n) {
      switch (n) {
        case 0x0: lcdWrReg(A, 12, LEFT); break; case 0x1: lcdWrReg(B, 12, LEFT); break; case 0x2: lcdWrReg(C, 12, LEFT); break;
        case 0x3: lcdWrReg(AB, 6, LEFT); break; case 0x4: lcdWrReg(ABC, 4, LEFT); break; case 0x5: lcdWrReg(AB, 6, RIGHT); break;
        case 0x6: lcdWrReg(ABC, 4, RIGHT); break; case 0x7: lcdWrReg(A, 1, LEFT); break; case 0x8: lcdWrReg(B, 1, LEFT); break;
        case 0x9: lcdWrReg(C, 1, LEFT); break; case 0xa: lcdWrReg(A, 1, RIGHT); break; case 0xb: lcdWrReg(B, 1, RIGHT); break;
        case 0xc: lcdWrReg(C, 1, RIGHT); break; case 0xd: lcdWrReg(AB, 1, RIGHT); break; case 0xe: lcdWrReg(ABC, 1, LEFT); break; case 0xf: lcdWrReg(ABC, 1, RIGHT); break;
      }
    }
    function coconutWr() { lcdWrAnn(); }

    function displayReset() { coconutSetDisplayState(false); D.count = 0; for (var i = 0; i < DIGITS; i++) { D.a[i] = 0; D.b[i] = 0; D.c[i] = 0; } D.ann = 0; }
    function displayUpdate() {
      var j = 0;
      for (var i = LEFT; i >= RIGHT; i--) {
        var seg = 0;
        if (D.enable) {
          var bb = D.b[i];
          var code = ((D.c[i] << 6) + ((bb & 3) << 4) + D.a[i]) & 0x7f;
          seg = CG_SEG[code] | 0;
          switch (bb >> 2) { case 1: seg |= SEG_PERIOD; break; case 2: seg |= SEG_COLON; break; case 3: seg |= SEG_COMMA; break; }
          if (D.ann & (1 << i)) seg |= SEG_ANN;
        }
        segBuf[j++] = seg;
      }
    }
    function displayCycle() { if (D.count === 0) { displayUpdate(); D.count = 15; } else D.count--; }
    function displaySleep() { displayUpdate(); D.count = 15; if (!D.enable) M.carry = 1; }
    function displayWake() { coconutSetDisplayState(D.enable); displayUpdate(); D.count = 15; }

    // ======================= execution ================================
    function executeCycle() {
      chipEvent('cycle', 0);
      if (!M.awake) return false;
      if (M.instState === I_CXISA) M.prevpc = M.cxisaAddr; else M.prevpc = M.pc;
      var opcode = getUcode(M.prevpc);
      M.prevCarry = M.carry; M.carry = 0;
      switch (M.instState) {
        case I_NORMAL: M.pc = (M.pc + 1) & 0xffff; opFcn[opcode](opcode); break;
        case I_LONGBR: M.pc = (M.pc + 1) & 0xffff; opLongBranchWord2(opcode); break;
        case I_CXISA: opRomToCCycle2(opcode); break;
        case I_LDI: M.pc = (M.pc + 1) & 0xffff; opLdiCycle2(opcode); break;
        case I_SELPF: M.pc = (M.pc + 1) & 0xffff; opSmartPeriph(opcode); break;
        default: M.instState = I_NORMAL; break;
      }
      M.cycleCount++;
      return true;
    }
    function step() { do { executeCycle(); } while (M.instState !== I_NORMAL); return true; }

    // ======================= keyboard input ===========================
    function pressKey(keycode) {
      if ((!M.awake) && (!M.displayEnable) && (keycode !== 0x18)) return;  // deep sleep: only ON wakes
      M.keyBuf = keycode; M.keyDown = true;
      if (M.kbState === KB_IDLE) M.kbState = KB_PRESSED;
      M.awake = true;
      chipEvent('wake', 0);
    }
    function releaseKey() { M.keyDown = false; if (M.kbState === KB_PRESSED) M.kbState = KB_RELEASED; }

    // ======================= reset ====================================
    function reset() {
      M.cycleCount = 0;
      regZero(M.a, 0, WSIZE - 1); regZero(M.b, 0, WSIZE - 1); regZero(M.c, 0, WSIZE - 1);
      regZero(M.m, 0, WSIZE - 1); regZero(M.n, 0, WSIZE - 1);
      for (var i = 0; i < SSIZE; i++) M.s[i] = 0;
      M.p = 0; M.q = 0; M.qsel = false;
      for (i = 0; i < 16; i++) M.activeBank[i] = 0;
      M.awake = true; M.pc = 0; M.instState = I_NORMAL; M.carry = 1; M.kbState = KB_IDLE;
      chipEvent('reset', 0);
    }
    function clearMemory() { for (var a = 0; a < 1024; a++) if (M.ramExists[a]) regZero(M.ram[a], 0, WSIZE - 1); }

    // ======================= public API ===============================
    M.reset = reset;
    M.clearMemory = clearMemory;
    M.step = step;
    M.executeCycle = executeCycle;
    M.press = pressKey;
    M.release = releaseKey;
    M.segments = function () { return segBuf; };
    M.forceDisplayUpdate = displayUpdate;
    M.getUcode = getUcode;
    // RAM helpers for the debugger (side-effect free)
    M.ramPeek = function (regAddr, nib) { if (!M.ramExists[regAddr & 0x3ff]) return 0; return M.ram[regAddr & 0x3ff][nib & 0xf] & 0xf; };
    M.ramPoke = function (regAddr, nib, v) { if (M.ramExists[regAddr & 0x3ff]) M.ram[regAddr & 0x3ff][nib & 0xf] = v & 0xf; };
    M.WSIZE = WSIZE; M.DIGITS = DIGITS;

    reset();
    clearMemory();
    return M;
  };
})();
