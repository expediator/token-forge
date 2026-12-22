import { useState } from "react";
import { useWallet, useConnection } from "@solana/wallet-adapter-react";
import { WalletMultiButton } from "@solana/wallet-adapter-react-ui";
import { PublicKey, SystemProgram } from "@solana/web3.js";

interface TokenFormData {
  name: string;
  symbol: string;
  metadataUri: string;
  initialSupply: string;
}

export function CreateTokenForm() {
  const { publicKey, connected } = useWallet();
  const { connection } = useConnection();
  const [form, setForm] = useState<TokenFormData>({
    name: "", symbol: "", metadataUri: "", initialSupply: "1000000",
  });
  const [loading, setLoading] = useState(false);
  const [txSig, setTxSig] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  function handleChange(e: React.ChangeEvent<HTMLInputElement>) {
    setForm((prev) => ({ ...prev, [e.target.name]: e.target.value }));
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!connected || !publicKey) { setError("Connect wallet first"); return; }
    setLoading(true);
    setError(null);
    try {
      // In production: call Anchor program via @coral-xyz/anchor client
      // This is a stub that shows the UI flow
      await new Promise((r) => setTimeout(r, 1500));
      setTxSig("simulated_tx_" + Date.now());
    } catch (err: any) {
      setError(err.message ?? "Transaction failed");
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="max-w-lg mx-auto p-6 bg-gray-900 rounded-2xl border border-purple-800/40">
      <h2 className="text-xl font-bold text-white mb-6">Create SPL Token</h2>

      {!connected ? (
        <div className="text-center">
          <p className="text-gray-400 mb-4">Connect your Solana wallet to continue</p>
          <WalletMultiButton className="!bg-purple-600 hover:!bg-purple-500" />
        </div>
      ) : (
        <form onSubmit={handleSubmit} className="space-y-4">
          {[
            { label: "Token Name", name: "name", placeholder: "My Token" },
            { label: "Symbol", name: "symbol", placeholder: "MTK" },
            { label: "Metadata URI (IPFS/Arweave)", name: "metadataUri", placeholder: "https://arweave.net/..." },
            { label: "Initial Supply", name: "initialSupply", placeholder: "1000000" },
          ].map(({ label, name, placeholder }) => (
            <div key={name}>
              <label className="block text-sm text-gray-400 mb-1">{label}</label>
              <input
                name={name}
                value={form[name as keyof TokenFormData]}
                onChange={handleChange}
                placeholder={placeholder}
                className="w-full bg-gray-800 border border-gray-700 rounded-lg px-3 py-2 text-white placeholder:text-gray-600 focus:outline-none focus:border-purple-500"
                required
              />
            </div>
          ))}

          {error && <p className="text-red-400 text-sm">{error}</p>}
          {txSig && (
            <div className="bg-green-900/40 border border-green-500/40 rounded-lg p-3">
              <p className="text-green-400 text-sm font-mono break-all">Token created: {txSig}</p>
            </div>
          )}

          <button
            type="submit"
            disabled={loading}
            className="w-full bg-purple-600 hover:bg-purple-500 disabled:opacity-50 py-2.5 rounded-lg font-semibold text-white transition"
          >
            {loading ? "Creating Token…" : "Launch Token"}
          </button>
        </form>
      )}
    </div>
  );
}
