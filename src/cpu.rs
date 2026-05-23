use crate::bus::Bus;
use crate::opcode::*;

pub struct CPU<'a> {
    pub register_a: u8,
    pub register_x: u8,
    pub register_y: u8,
    pub stack_pointer: u8,
    pub status: u8, // Carry, Zero, Interrupt Disable, Decimal Mode, Break Command, Overflow, Negative
    pub program_counter: u16,
    pub bus: Bus<'a>,
}

const CARRY: u8 = 0b0000_0001;
const ZERO: u8 = 0b0000_0010;
const INTERRUPT_DISABLE: u8 = 0b0000_0100;
const DECIMAL_MODE: u8 = 0b0000_1000;
const BREAK: u8 = 0b0001_0000;
const BREAK2: u8 = 0b0010_0000;
const OVERFLOW: u8 = 0b0100_0000;
const NEGATIVE: u8 = 0b1000_0000;

const STACK_RESET: u8 = 0xFD;

#[derive(Debug)]
#[allow(non_camel_case_types)]
pub enum AddressingMode {
    Immediate,
    ZeroPage,
    ZeroPage_X,
    ZeroPage_Y,
    Absolute,
    Absolute_X,
    Absolute_Y,
    Indirect_X,
    Indirect_Y,
    NoneAddressing,
}
pub trait Mem {
    fn mem_read(&mut self, addr: u16) -> u8;
    fn mem_write(&mut self, addr: u16, data: u8);
    fn mem_read_u16(&mut self, pos: u16) -> u16 {
        let lo = self.mem_read(pos) as u16;
        let hi = self.mem_read(pos + 1) as u16;
        (hi << 8) | lo
    }
    fn mem_write_u16(&mut self, pos: u16, data: u16) {
        self.mem_write(pos, (data & 0xff) as u8);
        self.mem_write(pos + 1, (data >> 8) as u8);
    }
}
impl<'a> Mem for CPU<'a> {
    fn mem_read_u16(&mut self, pos: u16) -> u16 {
        self.bus.mem_read_u16(pos)
    }
    fn mem_write_u16(&mut self, pos: u16, data: u16) {
        self.bus.mem_write_u16(pos, data);
    }
    fn mem_read(&mut self, addr: u16) -> u8 {
        self.bus.mem_read(addr)
    }
    fn mem_write(&mut self, addr: u16, data: u8) {
        self.bus.mem_write(addr, data);
    }
}
impl<'a> CPU<'a> {
    pub fn new(bus: Bus<'a>) -> Self {
        CPU {
            register_a: 0,
            register_x: 0,
            register_y: 0,
            stack_pointer: 0xFF,
            status: 0,
            program_counter: 0,
            bus: bus,
        }
    }
    pub fn get_absolute_address(&mut self, mode: &AddressingMode, addr: u16) -> (u16, bool) {
        match mode {
            AddressingMode::Immediate => (addr, false),
            AddressingMode::ZeroPage => (self.mem_read(addr) as u16, false),
            AddressingMode::Absolute => (self.mem_read_u16(addr), false),
            AddressingMode::ZeroPage_X => (
                self.mem_read(addr).wrapping_add(self.register_x) as u16,
                false,
            ),
            AddressingMode::ZeroPage_Y => (
                self.mem_read(addr).wrapping_add(self.register_y) as u16,
                false,
            ),
            AddressingMode::Absolute_X => {
                let addr = self.mem_read_u16(addr);
                let target = addr.wrapping_add(self.register_x as u16);
                if target & 0xff00 == addr & 0xff00 {
                    (target, false)
                } else {
                    (target, true)
                }
            }
            AddressingMode::Absolute_Y => {
                let addr = self.mem_read_u16(addr);
                let target = addr.wrapping_add(self.register_y as u16);
                if target & 0xff00 == addr & 0xff00 {
                    (target, false)
                } else {
                    (target, true)
                }
            }
            AddressingMode::Indirect_X => {
                let ptr: u8 = self.mem_read(addr).wrapping_add(self.register_x);
                let lo = self.mem_read(ptr as u16);
                let hi = self.mem_read(ptr.wrapping_add(1) as u16);
                ((hi as u16) << 8 | (lo as u16), false)
            }
            AddressingMode::Indirect_Y => {
                let ptr: u8 = self.mem_read(addr);
                let lo = self.mem_read(ptr as u16);
                let hi = self.mem_read(ptr.wrapping_add(1) as u16);
                let addr = (hi as u16) << 8 | (lo as u16);
                let target = addr.wrapping_add(self.register_y as u16);
                if target & 0xff00 == addr & 0xff00 {
                    (target, false)
                } else {
                    (target, true)
                }
            }
            AddressingMode::NoneAddressing => {
                panic!("mode {:?} is not supported", mode);
            }
        }
    }
    fn get_operand_address(&mut self, mode: &AddressingMode) -> (u16, bool) {
        self.get_absolute_address(mode, self.program_counter)
    }

    pub fn reset(&mut self) {
        self.register_a = 0;
        self.register_x = 0;
        self.register_y = 0;
        self.stack_pointer = STACK_RESET;
        self.status = INTERRUPT_DISABLE | BREAK2;

        // self.program_counter = 0x0600;
        self.program_counter = self.mem_read_u16(0xFFFC);
    }
    pub fn load_and_run(&mut self, program: Vec<u8>) {
        self.load(program);
        self.reset();
        self.run();
    }
    pub fn load(&mut self, program: Vec<u8>) {
        for i in 0..(program.len() as u16) {
            self.mem_write(0x0600 + i, program[i as usize]);
        }
        self.mem_write_u16(0xFFFC, 0x0600);
    }
    fn push_u8(&mut self, data: u8) {
        self.mem_write(0x0100 + self.stack_pointer as u16, data);
        self.stack_pointer = self.stack_pointer.wrapping_sub(1);
    }
    fn pop_u8(&mut self) -> u8 {
        self.stack_pointer = self.stack_pointer.wrapping_add(1);
        self.mem_read(0x0100 + self.stack_pointer as u16)
    }
    fn push_u16(&mut self, data: u16) {
        self.push_u8((data >> 8) as u8);
        self.push_u8((data & 0xFF) as u8);
    }
    fn pop_u16(&mut self) -> u16 {
        let lo = self.pop_u8() as u16;
        let hi = self.pop_u8() as u16;
        (hi << 8) | lo
    }
    fn lda(&mut self, mode: &AddressingMode) {
        let (addr, page_cross) = self.get_operand_address(mode);
        let value = self.mem_read(addr);
        self.register_a = value;
        self.update_zero_and_negative_flags(self.register_a);

        if page_cross {
            self.bus.tick(1);
        }
    }
    fn ldx(&mut self, mode: &AddressingMode) {
        let (addr, page_cross) = self.get_operand_address(&mode);
        let value = self.mem_read(addr);
        self.register_x = value;
        self.update_zero_and_negative_flags(self.register_x);

        if page_cross {
            self.bus.tick(1);
        }
    }
    fn ldy(&mut self, mode: &AddressingMode) {
        let (addr, page_cross) = self.get_operand_address(&mode);
        let value = self.mem_read(addr);
        self.register_y = value;
        self.update_zero_and_negative_flags(self.register_y);

        if page_cross {
            self.bus.tick(1);
        }
    }
    fn and(&mut self, mode: &AddressingMode) {
        let (addr, page_cross) = self.get_operand_address(mode);
        let value = self.mem_read(addr);
        self.register_a &= value;
        self.update_zero_and_negative_flags(self.register_a);

        if page_cross {
            self.bus.tick(1);
        }
    }

    fn add_to_register_a(&mut self, data: u8) {
        let result =
            self.register_a as u16 + data as u16 + if (self.status & CARRY) > 0 { 1 } else { 0 };

        if result > 0xFF {
            self.status |= CARRY;
        } else {
            self.status &= !CARRY;
        }
        let result = result as u8;
        if (result ^ data) & (result ^ self.register_a) & 0x80 != 0 {
            self.status |= OVERFLOW;
        } else {
            self.status &= !OVERFLOW;
        }

        self.update_zero_and_negative_flags(result);
        self.register_a = result;
    }
    fn adc(&mut self, mode: &AddressingMode) {
        let (addr, _page_cross) = self.get_operand_address(mode);
        let value = self.mem_read(addr);
        self.add_to_register_a(value);

        if _page_cross {
            self.bus.tick(1);
        }
    }
    fn asl_accumulator(&mut self) {
        let old_a = self.register_a;
        self.register_a <<= 1;
        if old_a >= 128 {
            self.status |= CARRY;
        } else {
            self.status &= !CARRY;
        }
        self.update_zero_and_negative_flags(self.register_a);
    }
    fn asl(&mut self, mode: &AddressingMode) -> u8 {
        let (addr, _) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);
        if data >= 128 {
            self.status |= CARRY;
        } else {
            self.status &= !CARRY;
        }
        let data = data << 1;
        self.mem_write(addr, data);
        self.update_zero_and_negative_flags(data);
        data
    }
    fn branch(&mut self, condition: bool) {
        if condition {
            let jump = self.mem_read(self.program_counter) as i8;
            let base_addr = self.program_counter.wrapping_add(1);
            let jump_addr = base_addr.wrapping_add(jump as u16);
            self.program_counter = jump_addr;

            if base_addr & 0xff00 == jump_addr & 0xff00 {
                self.bus.tick(1);
            } else {
                self.bus.tick(2);
            }
        }
    }
    fn bit_test(&mut self, mode: &AddressingMode) {
        let (addr, _) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);

        if self.register_a & data == 0 {
            self.status |= ZERO;
        } else {
            self.status &= !ZERO;
        }
        self.status = (self.status & 0b0011_1111) | (data & 0b1100_0000);
    }
    fn cmp(&mut self, reg: u8, mode: &AddressingMode) {
        let (addr, page_cross) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);
        if data <= reg {
            self.status |= CARRY;
        } else {
            self.status &= !CARRY;
        }
        self.update_zero_and_negative_flags(reg.wrapping_sub(data));

        if page_cross {
            self.bus.tick(1);
        }
    }
    fn dec(&mut self, mode: &AddressingMode) {
        let (addr, _) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);
        let result = data.wrapping_sub(1);
        self.update_zero_and_negative_flags(result);
        self.mem_write(addr, result);
    }
    fn dex(&mut self) {
        self.register_x = self.register_x.wrapping_sub(1);
        self.update_zero_and_negative_flags(self.register_x);
    }
    fn dey(&mut self) {
        self.register_y = self.register_y.wrapping_sub(1);
        self.update_zero_and_negative_flags(self.register_y);
    }
    fn eor(&mut self, mode: &AddressingMode) {
        let (addr, page_cross) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);
        self.register_a ^= data;
        self.update_zero_and_negative_flags(self.register_a);

        if page_cross {
            self.bus.tick(1);
        }
    }
    fn inc(&mut self, mode: &AddressingMode) {
        let (addr, _) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);
        let result = data.wrapping_add(1);
        self.update_zero_and_negative_flags(result);
        self.mem_write(addr, result);
    }
    fn inx(&mut self) {
        self.register_x = self.register_x.wrapping_add(1);
        self.update_zero_and_negative_flags(self.register_x);
    }
    fn iny(&mut self) {
        self.register_y = self.register_y.wrapping_add(1);
        self.update_zero_and_negative_flags(self.register_y);
    }
    fn lsr_accumulator(&mut self) {
        if self.register_a & 0x01 > 0 {
            self.status |= CARRY;
        } else {
            self.status &= !CARRY;
        }
        self.register_a >>= 1;
        self.update_zero_and_negative_flags(self.register_a);
    }
    fn lsr(&mut self, mode: &AddressingMode) -> u8 {
        let (addr, _) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);
        if data & 0x01 > 0 {
            self.status |= CARRY;
        } else {
            self.status &= !CARRY;
        }
        let data = data >> 1;
        self.update_zero_and_negative_flags(data);
        self.mem_write(addr, data);
        data
    }
    fn ora(&mut self, mode: &AddressingMode) {
        let (addr, page_cross) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);
        self.register_a |= data;
        self.update_zero_and_negative_flags(self.register_a);

        if page_cross {
            self.bus.tick(1);
        }
    }
    fn rol_accumulator(&mut self) {
        let old_a = self.register_a;
        let current_carry = self.status & CARRY;
        if old_a >= 128 {
            self.status |= CARRY;
        } else {
            self.status &= !CARRY;
        }
        self.register_a = (old_a << 1) | current_carry;
        self.update_zero_and_negative_flags(self.register_a);
    }
    fn rol(&mut self, mode: &AddressingMode) -> u8 {
        let (addr, _) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);
        let current_carry = self.status & CARRY;
        if data >= 128 {
            self.status |= CARRY;
        } else {
            self.status &= !CARRY;
        }
        let data = (data << 1) | current_carry;
        self.mem_write(addr, data);
        self.update_zero_and_negative_flags(data);
        data
    }
    fn ror_accumulator(&mut self) {
        let current_carry = (self.status & CARRY) << 7;
        if self.register_a & 0x01 > 0 {
            self.status |= CARRY;
        } else {
            self.status &= !CARRY;
        }
        self.register_a = (self.register_a >> 1) | current_carry;
        self.update_zero_and_negative_flags(self.register_a);
    }
    fn ror(&mut self, mode: &AddressingMode) -> u8 {
        let (addr, _) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);
        let current_carry = (self.status & CARRY) << 7;
        if data & 0x01 > 0 {
            self.status |= CARRY;
        } else {
            self.status &= !CARRY;
        }
        let data = (data >> 1) | current_carry;
        self.update_zero_and_negative_flags(data);
        self.mem_write(addr, data);
        data
    }
    fn sbc(&mut self, mode: &AddressingMode) {
        let (addr, page_cross) = self.get_operand_address(&mode);
        let data = self.mem_read(addr);
        self.add_to_register_a(!data);

        if page_cross {
            self.bus.tick(1);
        }
    }
    fn sta(&mut self, mode: &AddressingMode) {
        let (addr, _) = self.get_operand_address(&mode);
        self.mem_write(addr, self.register_a);
    }
    fn stx(&mut self, mode: &AddressingMode) {
        let (addr, _) = self.get_operand_address(&mode);
        self.mem_write(addr, self.register_x);
    }
    fn sty(&mut self, mode: &AddressingMode) {
        let (addr, _) = self.get_operand_address(&mode);
        self.mem_write(addr, self.register_y);
    }
    fn set_register_a(&mut self, nv: u8) {
        self.register_a = nv;
        self.update_zero_and_negative_flags(self.register_a);
    }
    fn set_register_x(&mut self, nv: u8) {
        self.register_x = nv;
        self.update_zero_and_negative_flags(self.register_x);
    }
    fn set_register_y(&mut self, nv: u8) {
        self.register_y = nv;
        self.update_zero_and_negative_flags(self.register_y);
    }
    fn update_zero_and_negative_flags(&mut self, result: u8) {
        if result == 0 {
            self.status |= ZERO;
        } else {
            self.status &= !ZERO;
        }
        if result & 0b1000_0000 != 0 {
            self.status |= NEGATIVE;
        } else {
            self.status &= !NEGATIVE;
        }
    }
    fn interrupt_nmi(&mut self) {
        self.push_u16(self.program_counter);
        let mut flag = self.status;
        flag |= BREAK2;
        flag &= !BREAK;
        self.push_u8(flag);
        self.status |= INTERRUPT_DISABLE;
        self.bus.tick(2);
        self.program_counter = self.mem_read_u16(0xFFFA);
    }
    fn interrupt_irq(&mut self) {
        if self.status & INTERRUPT_DISABLE != 0 {
            return;
        }
        self.push_u16(self.program_counter);
        let mut flag = self.status;
        flag |= BREAK2;
        flag &= !BREAK;
        self.push_u8(flag);
        self.status |= INTERRUPT_DISABLE;
        self.bus.tick(2);
        self.program_counter = self.mem_read_u16(0xFFFE);
    }
    fn interrupt_brk(&mut self) {
        self.push_u16(self.program_counter.wrapping_add(1));
        self.push_u8(self.status | BREAK | BREAK2);
        self.status |= INTERRUPT_DISABLE;
        self.program_counter = self.mem_read_u16(0xFFFE);
    }
    pub fn run(&mut self) {
        self.run_with_callback(|_| {});
    }
    pub fn run_with_callback<F>(&mut self, mut callback: F)
    where
        F: FnMut(&mut CPU),
    {
        loop {
            if let Some(_) = self.bus.poll_nmi_status() {
                self.interrupt_nmi();
            }
            callback(self);

            let opcode = self.mem_read(self.program_counter);
            self.program_counter += 1;
            let program_counter_state = self.program_counter;
            let op: &OpCode = *OPCODES_MAP.get(&opcode).unwrap();

            self.bus.tick(op.cycles as usize);

            match opcode {
                0x00 => {
                    // BRK
                    self.interrupt_brk();
                }
                0x40 => {
                    // RTI
                    self.status = self.pop_u8();
                    self.status &= !BREAK;
                    self.status |= BREAK2;
                    self.program_counter = self.pop_u16();
                }
                0xEA => continue, //NOP

                0x69 | 0x65 | 0x75 | 0x6D | 0x7D | 0x79 | 0x61 | 0x71 => {
                    self.adc(&op.mode);
                }
                0x29 | 0x25 | 0x35 | 0x2D | 0x3D | 0x39 | 0x21 | 0x31 => {
                    self.and(&op.mode);
                }
                0x0A => {
                    self.asl_accumulator();
                }
                0x06 | 0x16 | 0x0E | 0x1E => {
                    let _ = self.asl(&op.mode);
                }
                0x90 => {
                    // BCC
                    self.branch(self.status & CARRY == 0);
                }
                0xB0 => {
                    //BCS
                    self.branch(self.status & CARRY != 0);
                }
                0xF0 => {
                    //BEQ
                    self.branch(self.status & ZERO != 0);
                }
                0x30 => {
                    // BMI
                    self.branch(self.status & NEGATIVE != 0);
                }
                0xD0 => {
                    // BNE
                    self.branch(self.status & ZERO == 0);
                }
                0x10 => {
                    // BPL
                    self.branch(self.status & NEGATIVE == 0);
                }
                0x50 => {
                    // BVC
                    self.branch(self.status & OVERFLOW == 0);
                }
                0x70 => {
                    // BVS
                    self.branch(self.status & OVERFLOW != 0);
                }

                0x24 | 0x2C => {
                    //bit
                    self.bit_test(&op.mode);
                }

                0x18 => {
                    // CLC
                    self.status &= !CARRY;
                }
                0xD8 => {
                    // CLD
                    self.status &= !DECIMAL_MODE;
                }
                0x58 => {
                    // CLI
                    self.status &= !INTERRUPT_DISABLE;
                }
                0xB8 => {
                    // CLV
                    self.status &= !OVERFLOW;
                }
                0xC9 | 0xC5 | 0xD5 | 0xCD | 0xDD | 0xD9 | 0xC1 | 0xD1 => {
                    self.cmp(self.register_a, &op.mode);
                }
                0xE0 | 0xE4 | 0xEC => {
                    self.cmp(self.register_x, &op.mode);
                }
                0xC0 | 0xC4 | 0xCC => {
                    self.cmp(self.register_y, &op.mode);
                }

                0xC6 | 0xD6 | 0xCE | 0xDE => {
                    self.dec(&op.mode);
                }
                0xCA => {
                    self.dex();
                }
                0x88 => {
                    self.dey();
                }
                0x49 | 0x45 | 0x55 | 0x4D | 0x5D | 0x59 | 0x41 | 0x51 => {
                    self.eor(&op.mode);
                }
                0xE6 | 0xF6 | 0xEE | 0xFE => {
                    self.inc(&op.mode);
                }
                0xE8 => {
                    self.inx();
                }
                0xC8 => {
                    self.iny();
                }
                0x4C => {
                    // JMP Absolute
                    let addr = self.mem_read_u16(self.program_counter);
                    self.program_counter = addr;
                }
                0x6C => {
                    // JMP Absolute
                    let mem_addr = self.mem_read_u16(self.program_counter);
                    let indirect_addr = if mem_addr & 0x00FF == 0x00FF {
                        let lo = self.mem_read(mem_addr);
                        let hi = self.mem_read(mem_addr & 0xFF00);
                        ((hi as u16) << 8) | (lo as u16)
                    } else {
                        self.mem_read_u16(mem_addr)
                    };
                    self.program_counter = indirect_addr;
                }
                0x20 => {
                    // JSR
                    let target_addr = self.mem_read_u16(self.program_counter);
                    self.push_u16(self.program_counter + 2 - 1);
                    self.program_counter = target_addr;
                }
                0xA9 | 0xA5 | 0xB5 | 0xAD | 0xBD | 0xB9 | 0xA1 | 0xB1 => {
                    self.lda(&op.mode);
                }
                0xA2 | 0xA6 | 0xB6 | 0xAE | 0xBE => {
                    self.ldx(&op.mode);
                }
                0xA0 | 0xA4 | 0xB4 | 0xAC | 0xBC => {
                    self.ldy(&op.mode);
                }
                0x4A => {
                    self.lsr_accumulator();
                }
                0x46 | 0x56 | 0x4E | 0x5E => {
                    self.lsr(&op.mode);
                }
                0x09 | 0x05 | 0x15 | 0x0D | 0x1D | 0x19 | 0x01 | 0x11 => {
                    self.ora(&op.mode);
                }
                0x48 => {
                    // PHA
                    self.push_u8(self.register_a);
                }
                0x08 => {
                    // PHP
                    self.push_u8(self.status | BREAK | BREAK2);
                }
                0x68 => {
                    // PLA
                    self.register_a = self.pop_u8();
                    self.update_zero_and_negative_flags(self.register_a);
                }
                0x28 => {
                    // PLP
                    self.status = self.pop_u8() & 0b1110_1111;
                    self.status |= BREAK2;
                }
                0x2A => {
                    self.rol_accumulator();
                }
                0x26 | 0x36 | 0x2E | 0x3E => {
                    let _ = self.rol(&op.mode);
                }
                0x6A => {
                    self.ror_accumulator();
                }
                0x66 | 0x76 | 0x6E | 0x7E => {
                    let _ = self.ror(&op.mode);
                }
                0x60 => {
                    // RTS
                    self.program_counter = self.pop_u16() + 1;
                }
                0xE9 | 0xE5 | 0xF5 | 0xED | 0xFD | 0xF9 | 0xE1 | 0xF1 => {
                    self.sbc(&op.mode);
                }
                0x38 => {
                    // SEC
                    self.status |= CARRY;
                }
                0xF8 => {
                    // SED
                    self.status |= DECIMAL_MODE;
                }
                0x78 => {
                    // SEI
                    self.status |= INTERRUPT_DISABLE;
                }
                0x85 | 0x95 | 0x8D | 0x9D | 0x99 | 0x81 | 0x91 => {
                    self.sta(&op.mode);
                }
                0x86 | 0x96 | 0x8E => {
                    self.stx(&op.mode);
                }
                0x84 | 0x94 | 0x8C => {
                    self.sty(&op.mode);
                }
                0xAA => {
                    // TAX
                    self.set_register_x(self.register_a);
                }
                0xA8 => {
                    // TAY
                    self.set_register_y(self.register_a);
                }
                0xBA => {
                    // TSX
                    self.set_register_x(self.stack_pointer);
                }
                0x8A => {
                    // TXA
                    self.set_register_a(self.register_x);
                }
                0x9A => {
                    // TXS
                    self.stack_pointer = self.register_x;
                }
                0x98 => {
                    // TYA
                    self.set_register_a(self.register_y);
                }

                /* unofficial */
                0x4B => {
                    // ALR
                    let (addr, _) = self.get_operand_address(&op.mode);
                    let data = self.mem_read(addr);
                    self.register_a &= data;
                    self.lsr_accumulator();
                }
                0x0B | 0x2B => {
                    // ANC
                    self.and(&op.mode); // AND immediate
                    if self.status & NEGATIVE > 0 {
                        self.status |= CARRY;
                    } else {
                        self.status &= !CARRY;
                    }
                }
                0x6B => {
                    // ARR
                    self.and(&op.mode);
                    self.ror_accumulator();
                    let result = self.register_a;
                    let bit6 = (result & 0b0100_0000) >> 6;
                    let bit5 = (result & 0b0010_0000) >> 5;
                    if bit6 > 0 {
                        self.status |= CARRY;
                    } else {
                        self.status &= !CARRY;
                    }
                    if bit6 ^ bit5 > 0 {
                        self.status |= OVERFLOW;
                    } else {
                        self.status &= !OVERFLOW;
                    }
                }
                0xCB => {
                    // AXS
                    let (addr, _) = self.get_operand_address(&op.mode);
                    let data = self.mem_read(addr);

                    let x_and_a = self.register_a & self.register_x;
                    let result = x_and_a.wrapping_sub(data);

                    if data <= x_and_a {
                        self.status |= CARRY;
                    } else {
                        // Not Sure
                        self.status &= !CARRY;
                    }
                    self.register_x = result;
                    self.update_zero_and_negative_flags(result);
                }
                0xA3 | 0xA7 | 0xAF | 0xB3 | 0xB7 | 0xBF => {
                    // LAX
                    // self.lda(&op.mode);
                    let (addr, _) = self.get_operand_address(&op.mode);
                    let data = self.mem_read(addr);
                    self.register_a = data;
                    self.set_register_x(self.register_a);
                }
                0x83 | 0x87 | 0x8F | 0x97 => {
                    // SAX
                    let (addr, _) = self.get_operand_address(&op.mode);
                    self.mem_write(addr, self.register_a & self.register_x);
                }
                0xC3 | 0xC7 | 0xCF | 0xD3 | 0xD7 | 0xDB | 0xDF => {
                    // DCP
                    let (addr, _) = self.get_operand_address(&op.mode);
                    let mut data = self.mem_read(addr);
                    data = data.wrapping_sub(1);
                    self.mem_write(addr, data);
                    // self._update_zero_and_negative_flags(data);
                    if data <= self.register_a {
                        self.status |= CARRY;
                    } else {
                        self.status &= !CARRY;
                    }

                    self.update_zero_and_negative_flags(self.register_a.wrapping_sub(data));
                }
                0xE3 | 0xE7 | 0xEF | 0xF3 | 0xF7 | 0xFB | 0xFF => {
                    // ISC
                    // self.inc(&op.mode);
                    // self.sbc(&op.mode);
                    let (addr, _) = self.get_operand_address(&op.mode);
                    let data = self.mem_read(addr).wrapping_add(1);
                    self.mem_write(addr, data);
                    self.add_to_register_a(!data);
                }
                0x23 | 0x27 | 0x2F | 0x33 | 0x37 | 0x3B | 0x3F => {
                    // RLA
                    let data = self.rol(&op.mode);
                    self.register_a &= data;
                    self.update_zero_and_negative_flags(self.register_a);
                }
                0x63 | 0x67 | 0x6F | 0x73 | 0x77 | 0x7B | 0x7F => {
                    // RRA
                    let data = self.ror(&op.mode);
                    self.add_to_register_a(data);
                }
                0x03 | 0x07 | 0x0F | 0x13 | 0x17 | 0x1B | 0x1F => {
                    let data = self.asl(&op.mode);
                    self.register_a |= data;
                    self.update_zero_and_negative_flags(self.register_a);
                }
                0x43 | 0x47 | 0x4F | 0x53 | 0x57 | 0x5B | 0x5F => {
                    let data = self.lsr(&op.mode);
                    self.register_a ^= data;
                    self.update_zero_and_negative_flags(self.register_a);
                }
                0xEB => {
                    self.sbc(&op.mode);
                }
                0x1A | 0x3A | 0x5A | 0x7A | 0xDA | 0xFA | 0x02 | 0x12 | 0x22 | 0x32 | 0x42
                | 0x52 | 0x62 | 0x72 | 0x92 | 0xb2 | 0xd2 | 0xf2 => {
                    // NOP
                    continue;
                }
                0x80 | 0x82 | 0x89 | 0xC2 | 0xE2 | 0x0C | 0x1C | 0x3C | 0x5C | 0x7C | 0xDC
                | 0xFC | 0x04 | 0x44 | 0x64 | 0x14 | 0x34 | 0x54 | 0x74 | 0xD4 | 0xF4 => {
                    // NOP
                    let (addr, page_cross) = self.get_operand_address(&op.mode);
                    let _ = self.mem_read(addr);
                    if page_cross {
                        self.bus.tick(1);
                    }
                }
                0x8B | 0x93 | 0x9B | 0x9C | 0x9E | 0x9F | 0xAB | 0xBB => {
                    unreachable!("Unstable.")
                } // _ => todo!(),
            }

            if self.program_counter == program_counter_state {
                self.program_counter += (op.bytes - 1) as u16;
            }
        }
    }
}
