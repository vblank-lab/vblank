# Componentes de terceiros da build vblank.lab

A build é baseada no larp/gellhorn e outros ports (GPLv3, código aberto). Junto com ela vêm
os componentes abaixo, cada um com a sua licença. Nenhum arquivo do jogo vem na build.

## SDL 3 (`bin/SDL3.dll`)

Release oficial `release-3.4.22` de https://github.com/libsdl-org/SDL
(`SDL3-3.4.22-win32-x64.zip`, SHA-256 do zip e do `SDL3.dll` anotados no manifesto da build).
Lê controles genéricos, Switch Pro e 8BitDo.

    Copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>

    This software is provided 'as-is', without any express or implied
    warranty.  In no event will the authors be held liable for any damages
    arising from the use of this software.

    Permission is granted to anyone to use this software for any purpose,
    including commercial applications, and to alter it and redistribute it
    freely, subject to the following restrictions:

    1. The origin of this software must not be misrepresented; you must not
       claim that you wrote the original software. If you use this software
       in a product, an acknowledgment in the product documentation would be
       appreciated but is not required.
    2. Altered source versions must be plainly marked as such, and must not be
       misrepresented as being the original software.
    3. This notice may not be removed or altered from any source distribution.

## SDL_GameControllerDB (`bin/gamecontrollerdb.txt`)

Arquivo `gamecontrollerdb.txt` de https://github.com/mdqinc/SDL_GameControllerDB
(commit e SHA-256 anotados no manifesto da build). Mapeamentos de controles feitos pela
comunidade. Licença zlib:

    Copyright (C) 1997-2025 Sam Lantinga <slouken@libsdl.org>

    This software is provided 'as-is', without any express or implied
    warranty.  In no event will the authors be held liable for any damages
    arising from the use of this software.

    Permission is granted to anyone to use this software for any purpose,
    including commercial applications, and to alter it and redistribute it
    freely, subject to the following restrictions:

    1. The origin of this software must not be misrepresented; you must not
       claim that you wrote the original software. If you use this software
       in a product, an acknowledgment in the product documentation would be
       appreciated but is not required.
    2. Altered source versions must be plainly marked as such, and must not be
       misrepresented as being the original software.
    3. This notice may not be removed or altered from any source distribution.

## NVIDIA DLSS (`bin/dlss/`)

`nvngx_dlss.dll` (upscaler DLSS) e `nvngx_dlssg.dll` (geração de quadros DLSS), versão 310.9.16 de produção,
copiadas sem mudança de https://github.com/NVIDIA/DLSS (tag `v310.9.16`, pasta `lib/Windows_x86_64/rel`), com a assinatura
digital da NVIDIA. Só são usadas em placas NVIDIA GeForce RTX. Licença: "NVIDIA RTX SDKs LICENSE" (v. March 14, 2024), cópia
em `bin/dlss/LICENSE-NVIDIA-RTX-SDKs.txt`. NVIDIA, GeForce, RTX e DLSS são marcas da NVIDIA Corporation, usadas só para
dizer de que se trata. O vblank.lab não é da NVIDIA nem tem apoio dela.

## AMD FidelityFX SDK (`bin/fsr/`)

DLLs de upscaling e geração de quadros da AMD (FSR), redistribuídas como o larp as distribui.
Licença MIT, Copyright (c) Advanced Micro Devices, Inc. https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK

## Microsoft DirectX 12 Agility SDK (`bin/D3D12/`)

`D3D12Core.dll` e `d3d12SDKLayers.dll`, redistribuíveis da Microsoft sob a licença do
DirectX 12 Agility SDK. https://devblogs.microsoft.com/directx/directx12agility/

## Microsoft Visual C++ Runtime (`bin/vcruntime140.dll`, `bin/vcruntime140_1.dll`, `bin/msvcp140.dll`)

Redistribuíveis do Visual Studio, sem alteração e com a assinatura digital da Microsoft.
