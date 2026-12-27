-- A signed-in person sees the role they have in each of their tenants, before
-- choosing one. The memberships read here are already limited to their own.
CREATE POLICY own_roles ON kernel.roles
    FOR SELECT USING (kernel.signed_in_user() IS NOT NULL AND EXISTS (
        SELECT FROM kernel.memberships m
        WHERE m.tenant_id = roles.tenant_id AND m.role_id = roles.id
          AND m.user_id = kernel.signed_in_user()
    ));
