from .istftnet import Decoder
from .modules import CustomAlbert, ProsodyPredictor, TextEncoder
from dataclasses import dataclass
from huggingface_hub import hf_hub_download
from loguru import logger
from transformers import AlbertConfig
from typing import Dict, Optional, Union
import json
import math
import numbers
import torch

# Every top-level component the checkpoint must provide. A missing one would
# otherwise stay randomly initialized and still be used at inference.
REQUIRED_COMPONENTS = ('bert', 'bert_encoder', 'predictor', 'text_encoder', 'decoder')

# Buffers that CustomSTFT (the disable_complex backend) creates itself. The
# checkpoint is saved from the complex backend, which has none of these, so they
# are the only keys allowed to be missing, and only for the decoder.
REGENERATED_STFT_BUFFERS = frozenset({
    'window', 'window_sq',
    'weight_forward_real', 'weight_forward_imag',
    'weight_backward_real', 'weight_backward_imag',
})

# The pitch predictor's first block applies instance norm before upsampling, and
# a single time step has no variance to normalize. Reject shorter alignments.
MIN_FRAMES = 2


class FrameBudgetError(ValueError):
    """Predicted audio length exceeds the allowed frame budget."""


class KModel(torch.nn.Module):
    '''
    KModel is a torch.nn.Module with 2 main responsibilities:
    1. Init weights, downloading config.json + model.pth from HF if needed
    2. forward(phonemes: str, ref_s: FloatTensor) -> (audio: FloatTensor)

    You likely only need one KModel instance, and it can be reused across
    multiple KPipelines to avoid redundant memory allocation.

    Unlike KPipeline, KModel is language-blind.

    KModel stores self.vocab and thus knows how to map phonemes -> input_ids,
    so there is no need to repeatedly download config.json outside of KModel.

    Inference is single-item only: input_ids is (1, T) and ref_s is (1, 256).
    '''

    MODEL_NAMES = {
        'hexgrad/Kokoro-82M': 'kokoro-v1_0.pth',
        'hexgrad/Kokoro-82M-v1.1-zh': 'kokoro-v1_1-zh.pth',
    }

    def __init__(
        self,
        repo_id: Optional[str] = None,
        config: Union[Dict, str, None] = None,
        model: Optional[str] = None,
        disable_complex: bool = False,
        max_frames: int = 20_000
    ):
        super().__init__()
        if repo_id is None:
            repo_id = 'hexgrad/Kokoro-82M'
            print(f"WARNING: Defaulting repo_id to {repo_id}. Pass repo_id='{repo_id}' to suppress this warning.")
        self.repo_id = repo_id
        self.disable_complex = disable_complex   # KModelForONNX checks this
        # Upper bound on predicted frames per request. Expanded features grow
        # linearly with frames, so this bounds the memory a request can use.
        self.max_frames = max_frames
        if not isinstance(config, dict):
            if not config:
                logger.debug("No config provided, downloading from HF")
                config = hf_hub_download(repo_id=repo_id, filename='config.json')
            with open(config, 'r', encoding='utf-8') as r:
                config = json.load(r)
                logger.debug(f"Loaded config: {config}")
        self.vocab = config['vocab']
        self.bert = CustomAlbert(AlbertConfig(vocab_size=config['n_token'], **config['plbert']))
        self.bert_encoder = torch.nn.Linear(self.bert.config.hidden_size, config['hidden_dim'])
        self.context_length = self.bert.config.max_position_embeddings
        self.predictor = ProsodyPredictor(
            style_dim=config['style_dim'], d_hid=config['hidden_dim'],
            nlayers=config['n_layer'], max_dur=config['max_dur'], dropout=config['dropout']
        )
        self.text_encoder = TextEncoder(
            channels=config['hidden_dim'], kernel_size=config['text_encoder_kernel_size'],
            depth=config['n_layer'], n_symbols=config['n_token']
        )
        self.decoder = Decoder(
            dim_in=config['hidden_dim'], style_dim=config['style_dim'],
            dim_out=config['n_mels'], disable_complex=disable_complex, **config['istftnet']
        )
        if not model:
            model = hf_hub_download(repo_id=repo_id, filename=KModel.MODEL_NAMES[repo_id])

        checkpoint = torch.load(model, map_location='cpu', weights_only=True)

        # 1. Validate top-level components BEFORE loading any of them.
        missing = [k for k in REQUIRED_COMPONENTS if k not in checkpoint]
        unknown = [k for k in checkpoint if k not in REQUIRED_COMPONENTS]
        if missing or unknown:
            raise ValueError(
                f"Checkpoint {model!r} has wrong components: "
                f"missing={missing}, unexpected={unknown}"
            )

        # 2. Normalize prefixes for every component, then load. Nothing is loaded
        #    until all prefix checks have passed.
        state_dicts = {
            key: self._strip_module_prefix(key, checkpoint[key])
            for key in REQUIRED_COMPONENTS
        }
        for key in REQUIRED_COMPONENTS:
            self._load_component(key, state_dicts[key], disable_complex)

    @staticmethod
    def _strip_module_prefix(key: str, state_dict: Dict) -> Dict:
        """Strip a DataParallel 'module.' prefix only if EVERY key has it."""
        prefix = 'module.'
        n_prefixed = sum(k.startswith(prefix) for k in state_dict)
        if n_prefixed == 0:
            return state_dict
        if n_prefixed != len(state_dict):
            raise ValueError(
                f"{key}: mixed prefixed/unprefixed keys "
                f"({n_prefixed} of {len(state_dict)} start with {prefix!r})"
            )
        return {k[len(prefix):]: v for k, v in state_dict.items()}

    @staticmethod
    def _is_regenerated_stft_buffer(name: str) -> bool:
        parts = name.split('.')
        return len(parts) >= 2 and parts[-2] == 'stft' and parts[-1] in REGENERATED_STFT_BUFFERS

    def _load_component(self, key: str, state_dict: Dict, disable_complex: bool) -> None:
        module = getattr(self, key)
        if key == 'decoder' and disable_complex:
            # The non-complex STFT registers buffers the checkpoint doesn't have.
            # Allow exactly those to be missing, nothing else.
            result = module.load_state_dict(state_dict, strict=False)
            bad_missing = [k for k in result.missing_keys if not self._is_regenerated_stft_buffer(k)]
            if bad_missing or result.unexpected_keys:
                raise ValueError(
                    f"{key}: incompatible checkpoint: "
                    f"missing={bad_missing}, unexpected={list(result.unexpected_keys)}"
                )
        else:
            # Strict: shape mismatches, missing and unexpected keys all raise.
            module.load_state_dict(state_dict, strict=True)

    @property
    def device(self):
        return self.bert.device

    @dataclass
    class Output:
        audio: torch.FloatTensor
        pred_dur: Optional[torch.LongTensor] = None

    @torch.no_grad()
    def forward_with_tokens(
        self,
        input_ids: torch.LongTensor,
        ref_s: torch.FloatTensor,
        speed: float = 1
    ) -> tuple[torch.FloatTensor, torch.LongTensor]:
        # Single-item contract. Batches would need a per-item alignment, which
        # this path doesn't build, so reject them instead of failing deep inside.
        if input_ids.dim() != 2 or input_ids.shape[0] != 1:
            raise ValueError(
                f"input_ids must have shape (1, T); got {tuple(input_ids.shape)}. "
                "Only single-item inference is supported."
            )
        if ref_s.shape[0] != 1:
            raise ValueError(
                f"ref_s must have a batch size of 1; got {ref_s.shape[0]}. "
                "Only single-item inference is supported."
            )
        # Tensor speeds (ONNX tracing) skip this Python-side check.
        if not isinstance(speed, torch.Tensor):
            if (isinstance(speed, bool) or not isinstance(speed, numbers.Real)
                    or not math.isfinite(speed) or speed <= 0):
                raise ValueError(f"speed must be a finite number greater than 0; got {speed!r}")

        input_lengths = torch.full(
            (input_ids.shape[0],), 
            input_ids.shape[-1], 
            device=input_ids.device,
            dtype=torch.long
        )

        text_mask = torch.arange(input_lengths.max()).unsqueeze(0).expand(input_lengths.shape[0], -1).type_as(input_lengths)
        text_mask = torch.gt(text_mask+1, input_lengths.unsqueeze(1)).to(self.device)
        bert_dur = self.bert(input_ids, attention_mask=(~text_mask).int())
        d_en = self.bert_encoder(bert_dur).transpose(-1, -2)
        s = ref_s[:, 128:]
        d = self.predictor.text_encoder(d_en, s, input_lengths, text_mask)
        x, _ = self.predictor.lstm(d)
        duration = self.predictor.duration_proj(x)
        duration = torch.sigmoid(duration).sum(axis=-1) / speed
        frames = torch.round(duration).clamp(min=1)

        # Enforce the frame budget BEFORE converting to indices or expanding any
        # features. Checked on the float values so an inf/huge result is caught
        # before .long() can overflow. `not (x <= max)` also rejects NaN.
        total_frames = float(frames.sum().item())
        if not (total_frames <= self.max_frames):
            raise FrameBudgetError(
                f"Predicted {total_frames:.0f} frames exceeds the budget of "
                f"{self.max_frames} (speed={speed}). Increase speed or shorten the input."
            )
        if total_frames < MIN_FRAMES:
            raise ValueError(
                f"Predicted {total_frames:.0f} frame(s), but at least {MIN_FRAMES} are required "
                f"(speed={speed}). Lower the speed or provide more tokens."
            )
        pred_dur = frames.long()[0]   # drop only the batch dimension -> (T,)

        # Expand per-token features to per-frame features by indexing, instead
        # of building a (tokens x frames) one-hot matrix and multiplying by it.
        indices = torch.repeat_interleave(torch.arange(input_ids.shape[1], device=self.device), pred_dur)
        en = d.transpose(-1, -2).index_select(2, indices)
        F0_pred, N_pred = self.predictor.F0Ntrain(en, s)
        t_en = self.text_encoder(input_ids, input_lengths, text_mask)
        asr = t_en.index_select(2, indices)
        audio = self.decoder(asr, F0_pred, N_pred, ref_s[:, :128]).squeeze()
        return audio, pred_dur

    def forward(
        self,
        phonemes: str,
        ref_s: torch.FloatTensor,
        speed: float = 1,
        return_output: bool = False
    ) -> Union['KModel.Output', torch.FloatTensor]:
        input_ids = list(filter(lambda i: i is not None, map(lambda p: self.vocab.get(p), phonemes)))
        logger.debug(f"phonemes: {phonemes} -> input_ids: {input_ids}")
        assert len(input_ids)+2 <= self.context_length, (len(input_ids)+2, self.context_length)
        input_ids = torch.LongTensor([[0, *input_ids, 0]]).to(self.device)
        ref_s = ref_s.to(self.device)
        audio, pred_dur = self.forward_with_tokens(input_ids, ref_s, speed)
        audio = audio.squeeze().cpu()
        pred_dur = pred_dur.cpu() if pred_dur is not None else None
        logger.debug(f"pred_dur: {pred_dur}")
        return self.Output(audio=audio, pred_dur=pred_dur) if return_output else audio

class KModelForONNX(torch.nn.Module):
    def __init__(self, kmodel: KModel):
        super().__init__()
        if not kmodel.disable_complex:
            raise ValueError(
                "KModelForONNX requires KModel(..., disable_complex=True). The default "
                "complex backend calls torch.stft(return_complex=True), which the legacy "
                "ONNX exporter rejects."
            )
        self.kmodel = kmodel

    def forward(
        self,
        input_ids: torch.LongTensor,
        ref_s: torch.FloatTensor,
        speed: float = 1
    ) -> tuple[torch.FloatTensor, torch.LongTensor]:
        waveform, duration = self.kmodel.forward_with_tokens(input_ids, ref_s, speed)
        return waveform, duration