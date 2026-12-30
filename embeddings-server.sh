# embeddinggemma-2 can be downloaded from https://huggingface.co/ggml-org/embeddinggemma-2-GGUF

MODEL_DIRECTORY="${1:-.}"
PORT="${2:-8081}"

if [ -n "$LLAMA_PREFIX" ]; then
	LLAMA_SERVER="$LLAMA_PREFIX/build/bin/llama-server"
else
	LLAMA_SERVER="llama-server"
fi

"$LLAMA_SERVER" --port $PORT \
	-m $MODEL_DIRECTORY/embeddinggemma-2-BF16.gguf --embeddings