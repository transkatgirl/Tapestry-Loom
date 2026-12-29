MODEL_DIRECTORY="${1:-.}"
PORT="${2:-8080}"

if [ -n "$LLAMA_PREFIX" ]; then
	LLAMA_SERVER="$LLAMA_PREFIX/build/bin/llama-server"
else
	LLAMA_SERVER="llama-server"
fi

# If you plan on analyzing logprobs or using greedy sampling, you may want to consider disabling continuous batching using --no-cont-batching. This significantly improves determinism at the expense of performance.

"$LLAMA_SERVER" --port $PORT \
	--models-dir $MODEL_DIRECTORY --sleep-idle-seconds 1200 \
	--fit on --fit-target 8192 --models-max 1 \
	--temp 1.0 --top-k 0 --top-p 1.0 --min-p 0.0 --typical 1.0 --top-nsigma -1 --xtc-probability 0 --repeat-penalty 1.0 --presence-penalty 0 --frequency-penalty 0 --dry-multiplier 0 --dynatemp-range 0 --mirostat 0 --adaptive-target -1
	# Leave the model's output distribution unchanged; Sampling parameter defaults for chat models do not generalize to how base models are used.