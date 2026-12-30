use super::with_state;
use efivar::{
    Error, Result, VarEnumerator, VarManager, VarReader, VarWriter,
    efi::{Variable, VariableFlags},
};
pub struct Memory;
impl VarEnumerator for Memory {
    fn get_all_vars(&self) -> Result<Box<dyn Iterator<Item = Variable> + '_>> {
        let names: Vec<_> = with_state(|s| s.firmware.keys().map(|k| Variable::new(k)).collect());
        Ok(Box::new(names.into_iter()))
    }
}
impl VarReader for Memory {
    fn read(&self, var: &Variable) -> Result<(Vec<u8>, VariableFlags)> {
        with_state(|s| {
            let bytes = s
                .firmware
                .get(var.name())
                .ok_or_else(|| Error::VarNotFound { var: var.clone() })?;
            if var.name() == "BootNext" && s.boot_readback_error {
                return Err(Error::PermissionDenied { var: var.clone() });
            }
            Ok((bytes.clone(), VariableFlags::default()))
        })
    }
}
impl VarWriter for Memory {
    fn write(&mut self, var: &Variable, _: VariableFlags, bytes: &[u8]) -> Result<()> {
        with_state(|s| s.firmware.insert(var.name().to_owned(), bytes.to_vec()));
        Ok(())
    }
    fn delete(&mut self, var: &Variable) -> Result<()> {
        with_state(|s| s.firmware.remove(var.name()));
        Ok(())
    }
}
impl VarManager for Memory {}
