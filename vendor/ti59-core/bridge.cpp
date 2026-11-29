// Rust bridge to Calc-U-59, GPL-3.0. All arithmetic and key decoding stay in the ROM.
#include "TI59Machine.hpp"
#include <algorithm>
#include <cstring>
#include <new>

extern "C" {
int ti_reference_snapshot(void* ptr,uint16_t* out) noexcept {
 auto m=static_cast<TI59Machine*>(ptr);auto s=m->snapshotCPU();int n=0;
 for(auto v:{s.pc,s.KR,s.SR,s.fA,s.fB,s.EXT,s.PREG,s.flags,s.m_libAddr})out[n++]=v;
 for(auto v:{s.R5,s.digit,s.REG_ADDR,s.RAM_ADDR,s.RAM_OP,s.m_libAddrReadPos})out[n++]=v;
 for(auto r:{s.A,s.B,s.C,s.D,s.E,s.Sout})for(int i=0;i<16;i++)out[n++]=r[i];
 for(int r=0;r<16;r++)for(int i=0;i<16;i++)out[n++]=s.SCOM[r][i];
 for(int r=0;r<120;r++){uint8_t data[16];m->copyRAMReg(r,data);for(auto v:data)out[n++]=v;}
 return n;
}
void* ti_new(const uint16_t* rom, size_t nr, const uint8_t* constants, size_t nc, const uint8_t* library, size_t nl) noexcept {
    try {
        if(nr!=6144 || nc!=1024) return nullptr;
        auto m=new TI59Machine(MachineVariant::TI59);
        m->loadROM(rom,nr);m->loadConstants(constants,nc);
        if(nl) m->loadLibrary(library,nl);
        m->setPrinterConnected(false);m->reset();
        m->stepN(30000,false);
        return m;
    } catch (...) {return nullptr;}
}
void ti_delete(void* ptr) noexcept {delete static_cast<TI59Machine*>(ptr);}
void ti_steps(void* ptr,unsigned n) noexcept {static_cast<TI59Machine*>(ptr)->stepN(n,false);}
int ti_idle(void* ptr) noexcept {auto m=static_cast<TI59Machine*>(ptr);return m->pc()>=0x0627 && m->pc()<=0x0660;}
void ti_key(void* ptr,int code,int down) noexcept {
    if(code/10<1 || code/10>9 || code%10<1 || code%10>5)return;
    static constexpr int bits[]={0,1,2,3,5,6};auto m=static_cast<TI59Machine*>(ptr);
    if(down)m->pressKey(bits[code%10],code/10);else m->releaseKey(bits[code%10],code/10);
}
// Left-to-right display, including actual blank cells, punctuation and blink.
void ti_display(void* ptr,uint8_t* glyph,uint8_t* punctuation,uint8_t* lit) noexcept {
    auto d=static_cast<TI59Machine*>(ptr)->takeDisplay();
    for(int j=0;j<12;j++){
        int i=11-j;glyph[j]=' ';punctuation[j]=d.dpDuty[i]>0;lit[j]=d.digitDuty[i]>0;
        if(!lit[j])continue;
        switch(d.ctrl[i]){
            case 0:case 1:case 8:case 9:glyph[j]='0'+(d.digits[i]&15)%10;break;
            case 2:glyph[j]='"';break;case 4:glyph[j]='\'';break;
            case 5:glyph[j]='o';break;case 6:glyph[j]='-';break;
        }
    }
}
int ti_program_step(void* ptr,int n) noexcept {if(n<0||n>=960)return -1;return static_cast<TI59Machine*>(ptr)->readProgramStep(n);}
double ti_register(void* ptr,int n) noexcept {if(n<0||n>=100)return 0;return static_cast<TI59Machine*>(ptr)->readDataReg(n);}
int ti_partition(void* ptr) noexcept {return static_cast<TI59Machine*>(ptr)->partitionProgramRegs();}
void ti_reset(void* ptr) noexcept {static_cast<TI59Machine*>(ptr)->reset();static_cast<TI59Machine*>(ptr)->stepN(30000,false);}
void ti_save_ram(void* ptr,uint8_t* out) noexcept {static_cast<TI59Machine*>(ptr)->serialiseRAM(out);}
void ti_load_ram(void* ptr,const uint8_t* data) noexcept {static_cast<TI59Machine*>(ptr)->deserialiseRAM(data);}
void ti_printer(void* ptr,int connected) noexcept {static_cast<TI59Machine*>(ptr)->setPrinterConnected(connected!=0);}
int ti_printout(void* ptr,char* out,int cap) noexcept {
    try {std::string text;for(auto& line:static_cast<TI59Machine*>(ptr)->drainPrinterLines()){text+=line;text+='\n';}
    auto n=std::min(static_cast<int>(text.size()),cap);std::memcpy(out,text.data(),n);return n;}catch(...){return 0;}
}
void ti_insert_card(void* ptr,const uint8_t* data,size_t size) noexcept {static_cast<TI59Machine*>(ptr)->insertCard(data,size);}
int ti_eject_card(void* ptr,uint8_t* out,int cap) noexcept {
    try{auto data=static_cast<TI59Machine*>(ptr)->cardEject();auto n=std::min(static_cast<int>(data.size()),cap);std::memcpy(out,data.data(),n);return n;}catch(...){return 0;}
}
}
