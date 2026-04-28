#![cfg_attr(not(any(test, feature = "export-abi")), no_main)]
extern crate alloc;

use stylus_sdk::alloy_primitives::{Address, U256, U8};
use stylus_sdk::prelude::*;
use stylus_sdk::storage::{
    StorageAddress, StorageBool, StorageMap, StorageString, StorageU256, StorageU32, StorageU8,
};

pub const ATTR_TYPE_STRING: u8 = 0;
pub const ATTR_TYPE_UINT: u8 = 1;
pub const ATTR_TYPE_BOOL: u8 = 2;
pub const ATTR_TYPE_ADDRESS: u8 = 3;
pub const ATTR_TYPE_BYTES: u8 = 4;

#[storage]
pub struct Attribute {
    pub name: StorageString,
    pub attr_type: StorageU8,
    pub required: StorageBool,
    pub is_active: StorageBool,
}

#[storage]
pub struct SchemaVersion {
    pub merkle_root: StorageU256,
    pub block_number: StorageU256,
}

#[storage]
#[entrypoint]
pub struct SchemaRegistry {
    // schema_id => owner address
    pub schema_owner: StorageMap<U256, StorageAddress>,

    // schema_id => current version number
    pub schema_version: StorageMap<U256, StorageU32>,

    // schema_id => parent schema_id (0 if none)
    pub schema_parent: StorageMap<U256, StorageU256>,

    // schema_id => has_parent flag
    pub schema_has_parent: StorageMap<U256, StorageBool>,

    // schema_id => version => merkle root
    pub version_roots: StorageMap<U256, StorageMap<U256, StorageU256>>,

    // schema_id => attribute index => Attribute
    pub attributes: StorageMap<U256, StorageMap<U256, Attribute>>,

    // schema_id => number of attributes
    pub attribute_count: StorageMap<U256, StorageU256>,

    // global nonce for generating schema IDs
    pub schema_nonce: StorageU256,
}

#[public]
impl SchemaRegistry {
    pub fn register_schema(
        &mut self,
        merkle_root: [u8; 32],
        parent_id: u32,
        has_parent: bool,
    ) -> Result<U256, Vec<u8>> {
        // generate a new unique schema ID from the nonce
        let nonce = self.schema_nonce.get();
        let schema_id = nonce + U256::from(1);
        self.schema_nonce.set(schema_id);

        // record the caller as owner
        let caller = self.vm().msg_sender();
        self.schema_owner.setter(schema_id).set(caller);

        // set version to 1
        self.schema_version
            .setter(schema_id)
            .set(alloy_primitives::U32::from(1u32));

        // store parent relationship
        self.schema_has_parent.setter(schema_id).set(has_parent);
        if has_parent {
            self.schema_parent
                .setter(schema_id)
                .set(U256::from(parent_id));
        }

        // store the initial merkle root under version 1
        let root_as_u256 = U256::from_be_bytes(merkle_root);
        self.version_roots
            .setter(schema_id)
            .setter(U256::from(1u32))
            .set(root_as_u256);

        Ok(schema_id)
    }

    pub fn update_schema(&mut self, schema_id: U256, merkle_root: [u8; 32]) -> Result<(), Vec<u8>> {
        // only the owner can update
        let caller = self.vm().msg_sender();
        let owner = self.schema_owner.getter(schema_id).get();
        if caller != owner {
            return Err(b"not schema owner".to_vec());
        }

        // bump the version
        let current = self.schema_version.getter(schema_id).get();
        let next = current + alloy_primitives::U32::from(1u32);
        self.schema_version.setter(schema_id).set(next);

        // store the new merkle root under the new version
        let root_as_u256 = U256::from_be_bytes(merkle_root);
        self.version_roots
            .setter(schema_id)
            .setter(U256::from(next))
            .set(root_as_u256);

        Ok(())
    }

    pub fn add_attribute(
        &mut self,
        schema_id: U256,
        name: alloc::string::String,
        attr_type: u8,
        required: bool,
    ) -> Result<(), Vec<u8>> {
        // only owner can add attributes
        let caller = self.vm().msg_sender();
        let owner = self.schema_owner.getter(schema_id).get();
        if caller != owner {
            return Err(b"not schema owner".to_vec());
        }

        // reject invalid attribute types
        if attr_type > ATTR_TYPE_BYTES {
            return Err(b"invalid attribute type".to_vec());
        }

        // get the current attribute count — this becomes the index
        let index = self.attribute_count.getter(schema_id).get();

        // write each field of the attribute
        let mut binding = self.attributes.setter(schema_id);
        let mut attr = binding.setter(index);
        attr.name.set_str(&name);
        attr.attr_type.set(U8::from(attr_type));
        attr.required.set(required);
        attr.is_active.set(true);

        // increment attribute count
        self.attribute_count
            .setter(schema_id)
            .set(index + U256::from(1));

        Ok(())
    }

    pub fn deprecate_attribute(&mut self, schema_id: U256, index: U256) -> Result<(), Vec<u8>> {
        // only owner can deprecate
        let caller = self.vm().msg_sender();
        let owner = self.schema_owner.getter(schema_id).get();
        if caller != owner {
            return Err(b"not schema owner".to_vec());
        }

        let mut binding = self.attributes.setter(schema_id);
        let mut attr = binding.setter(index);
        attr.is_active.set(false);

        Ok(())
    }
    pub fn get_attribute(
        &self,
        schema_id: U256,
        index: U256,
    ) -> Result<(alloc::string::String, u8, bool, bool), Vec<u8>> {
        let binding = self.attributes.getter(schema_id);
        let attr = binding.getter(index);

        Ok((
            attr.name.get_string(),
            attr.attr_type.get().to(),
            attr.required.get(),
            attr.is_active.get(),
        ))
    }

    pub fn get_attribute_count(&self, schema_id: U256) -> Result<U256, Vec<u8>> {
        Ok(self.attribute_count.getter(schema_id).get())
    }

    pub fn get_schema_version(&self, schema_id: U256) -> Result<u32, Vec<u8>> {
        Ok(self.schema_version.getter(schema_id).get().to())
    }

    pub fn get_schema_root_at_version(
        &self,
        schema_id: U256,
        version: u32,
    ) -> Result<U256, Vec<u8>> {
        Ok(self
            .version_roots
            .getter(schema_id)
            .getter(U256::from(version))
            .get())
    }

    pub fn get_schema_owner(&self, schema_id: U256) -> Result<Address, Vec<u8>> {
        Ok(self.schema_owner.getter(schema_id).get())
    }

    pub fn get_schema_has_parent(&self, schema_id: U256) -> Result<bool, Vec<u8>> {
        Ok(self.schema_has_parent.getter(schema_id).get())
    }

    pub fn get_schema_parent(&self, schema_id: U256) -> Result<U256, Vec<u8>> {
        Ok(self.schema_parent.getter(schema_id).get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stylus_sdk::alloy_primitives::address;
    use stylus_sdk::testing::*;

    #[test]
    fn test_register_schema_and_read_owner() {
        let caller = address!("f39Fd6e51aad88F6F4ce6aB8827279cffFb92266");

        let vm = TestVMBuilder::new().sender(caller).build();

        let mut contract = SchemaRegistry::from(&vm);

        let schema_id = contract
            .register_schema(
                [0u8; 32], // merkle_root
                0u32,      // parent_id — 0 means no parent
                false,     // has_parent
            )
            .unwrap();

        let owner = contract.get_schema_owner(schema_id).unwrap();
        assert_eq!(owner, caller);
    }

    #[test]
    fn test_version_incremetns_and_history_saves() {
        let caller = address!("f39Fd6e51aad88F6F4ce6aB8827279cffFb92266");

        let vm = TestVMBuilder::new().sender(caller).build();

        let mut contract = SchemaRegistry::from(&vm);

        let root_v1 = [1u8; 32];
        let schema_id = contract.register_schema(root_v1, 0u32, false).unwrap();

        let root_v2 = [2u8; 32];
        contract.update_schema(schema_id, root_v2).unwrap();

        let version = contract.get_schema_version(schema_id).unwrap();
        assert_eq!(version, 2u32);

        let stored_v1 = contract
            .get_schema_root_at_version(schema_id, 1u32)
            .unwrap();
        assert_eq!(stored_v1, U256::from_be_bytes(root_v1));

        let stored_v2 = contract
            .get_schema_root_at_version(schema_id, 2u32)
            .unwrap();
        assert_eq!(stored_v2, U256::from_be_bytes(root_v2));
    }

    #[test]
    fn test_child_schema_references_parent() {
        let caller = address!("f39Fd6e51aad88F6F4ce6aB8827279cffFb92266");

        let vm = TestVMBuilder::new().sender(caller).build();

        let mut contract = SchemaRegistry::from(&vm);

        let parent_id = contract.register_schema([1u8; 32], 0u32, false).unwrap();
        let child_id = contract
            .register_schema([2u8; 32], parent_id.to::<u32>(), true)
            .unwrap();
        let has_parent = contract.get_schema_has_parent(child_id).unwrap();
        assert!(has_parent);

        let stored_parent = contract.get_schema_parent(child_id).unwrap();
        assert_eq!(stored_parent, parent_id);

        let parent_has_parent = contract.get_schema_has_parent(parent_id).unwrap();
        assert!(!parent_has_parent);
    }

    #[test]
    fn test_add_attributes_and_read_back() {
        let caller = address!("f39Fd6e51aad88F6F4ce6aB8827279cffFb92266");
        let vm = TestVMBuilder::new().sender(caller).build();

        let mut contract = SchemaRegistry::from(&vm);

        let schema_id = contract.register_schema([1u8; 32], 0u32, false).unwrap();

        contract
            .add_attribute(
                schema_id,
                alloc::string::String::from("asset_issuer"),
                ATTR_TYPE_ADDRESS,
                true,
            )
            .unwrap();

        let (name, attr_type, required, is_active) =
            contract.get_attribute(schema_id, U256::ZERO).unwrap();

        assert_eq!(name, "asset_issuer");
        assert_eq!(attr_type, ATTR_TYPE_ADDRESS);
        assert!(required);
        assert!(is_active);

        let count = contract.get_attribute_count(schema_id).unwrap();
        assert_eq!(count, U256::from(1));
    }

    #[test]
    fn test_non_owner_cannot_add_attribute() {
        let owner = address!("f39Fd6e51aad88F6F4ce6aB8827279cffFb92266");
        let attacker = address!("1111111111111111111111111111111111111111");

        let vm = TestVMBuilder::new().sender(owner).build();
        let mut contract = SchemaRegistry::from(&vm);
        let schema_id = contract.register_schema([1u8; 32], 0u32, false).unwrap();

        // switch caller to attacker
        vm.set_sender(attacker);

        let result = contract.add_attribute(
            schema_id,
            alloc::string::String::from("evil_field"),
            ATTR_TYPE_STRING,
            false,
        );

        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_attribute_type_rejected() {
        let caller = address!("f39Fd6e51aad88F6F4ce6aB8827279cffFb92266");
        let vm = TestVMBuilder::new().sender(caller).build();
        let mut contract = SchemaRegistry::from(&vm);
        let schema_id = contract.register_schema([1u8; 32], 0u32, false).unwrap();

        // type 99 doesn't exist
        let result = contract.add_attribute(
            schema_id,
            alloc::string::String::from("bad_field"),
            99u8,
            false,
        );

        assert!(result.is_err());
    }

    #[test]
    fn test_deprecate_attribute() {
        let caller = address!("f39Fd6e51aad88F6F4ce6aB8827279cffFb92266");
        let vm = TestVMBuilder::new().sender(caller).build();
        let mut contract = SchemaRegistry::from(&vm);
        let schema_id = contract.register_schema([1u8; 32], 0u32, false).unwrap();

        contract
            .add_attribute(
                schema_id,
                alloc::string::String::from("old_field"),
                ATTR_TYPE_STRING,
                false,
            )
            .unwrap();

        contract.deprecate_attribute(schema_id, U256::ZERO).unwrap();

        let (_, _, _, is_active) = contract.get_attribute(schema_id, U256::ZERO).unwrap();
        assert!(!is_active);
    }

    #[test]
    fn test_non_owner_cannot_update_schema() {
        let owner = address!("f39Fd6e51aad88F6F4ce6aB8827279cffFb92266");
        let attacker = address!("1111111111111111111111111111111111111111");

        let vm = TestVMBuilder::new().sender(owner).build();
        let mut contract = SchemaRegistry::from(&vm);
        let schema_id = contract.register_schema([1u8; 32], 0u32, false).unwrap();

        vm.set_sender(attacker);

        let result = contract.update_schema(schema_id, [2u8; 32]);
        assert!(result.is_err());
    }
}
