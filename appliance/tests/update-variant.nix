# The fake update e2e.py publishes: the appliance system with one file more, so its store
# path differs and nothing else does (no kernel change, no service restarts). After the
# apply /etc/cakeos-attic-e2e-update exists; after the rollback it is gone again.
{
    environment.etc."cakeos-attic-e2e-update".text = "applied\n";
}
