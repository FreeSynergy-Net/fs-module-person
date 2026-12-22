//! The profile ports of an adapter that holds an fs-objects store in `.0`.
//!
//! Pattern: Adapter – `ProfileRepo` and `ProfileWrite` written ONCE for `StoreProfiles` and `PersonStore`; each method hands the
//! store to the free step of `profile_store` or `profile_write`. Deviation: a macro, because a blanket implementation over a
//! "holds a store" trait collides with the forwarding implementations of both ports for `&R`.

macro_rules! profile_ports {
    ($adapter:ident) => {
        #[async_trait::async_trait]
        impl<S: fs_objects::Store> crate::ProfileRepo for $adapter<S> {
            async fn page(
                &self,
                offset: usize,
                limit: usize,
            ) -> fs_objects::Result<Vec<crate::Profile>> {
                crate::profile_store::page_in(&self.0, offset, limit).await
            }

            async fn get(
                &self,
                id: fs_objects::ObjectId,
            ) -> fs_objects::Result<Option<crate::Profile>> {
                crate::profile_store::get_in(&self.0, id).await
            }

            async fn count(&self) -> fs_objects::Result<usize> {
                crate::profile_store::count_in(&self.0).await
            }
        }

        #[async_trait::async_trait]
        impl<S: fs_objects::Store> crate::ProfileWrite for $adapter<S> {
            async fn create_profile(
                &self,
                by: &fs_objects::By,
                new: crate::NewProfile,
            ) -> fs_objects::Result<crate::Profile> {
                crate::profile_steps::create_in(&self.0, by, new).await
            }

            async fn update_profile(
                &self,
                by: &fs_objects::By,
                id: fs_objects::ObjectId,
                expected: fs_kernel_types::Revision,
                patch: crate::ProfilePatch,
            ) -> fs_objects::Result<crate::Written<crate::Profile>> {
                crate::profile_steps::update_in(&self.0, by, id, expected, patch).await
            }

            async fn delete_profile(
                &self,
                by: &fs_objects::By,
                id: fs_objects::ObjectId,
                expected: fs_kernel_types::Revision,
            ) -> fs_objects::Result<crate::Written<()>> {
                crate::profile_steps::delete_in(&self.0, by, id, expected).await
            }

            async fn describe_profile(
                &self,
                by: &fs_objects::By,
                id: fs_objects::ObjectId,
                expected: fs_kernel_types::Revision,
                whom: &crate::Anchor,
            ) -> fs_objects::Result<crate::Written<crate::Profile>> {
                crate::profile_steps::describe_in(&self.0, by, id, expected, whom).await
            }
        }
    };
}

pub(crate) use profile_ports;
