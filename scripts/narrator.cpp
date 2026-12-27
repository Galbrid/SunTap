// Private local speech worker. The recognizer uses a different ONNX runtime.
#define NOMINMAX
#include <windows.h>
#include <mmsystem.h>
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <iostream>
#include <string>
#include <vector>
#include "sherpa-onnx/c-api/c-api.h"

static std::vector<char> render(const SherpaOnnxOfflineTts* voice, const std::string& text) {
    const auto* audio = SherpaOnnxOfflineTtsGenerate(voice, text.c_str(), 0, 1.05f);
    if (!audio) return {};
    std::vector<char> wav;
    if (audio->n > 0 && audio->n <= audio->sample_rate*15) {
        unsigned bytes = 2*audio->n;
        char header[45] = "RIFF....WAVEfmt ....\x01\0\x01\0........\x02\0\x10\0data....";
        auto put = [&](int at, unsigned n){std::memcpy(header+at,&n,4);};
        put(4,36+bytes); put(16,16); put(24,audio->sample_rate);
        put(28,2*audio->sample_rate); put(40,bytes);
        wav.assign(header,header+44);
        wav.reserve(44+bytes);
        for(int i=0;i<audio->n;i++){
            short sample=static_cast<short>(std::clamp(audio->samples[i],-1.f,1.f)*32767.f);
            wav.push_back(static_cast<char>(sample));
            wav.push_back(static_cast<char>(sample>>8));
        }
    }
    SherpaOnnxDestroyOfflineTtsGeneratedAudio(audio);
    return wav;
}
int main(int argc,char** argv) {
    SherpaOnnxOfflineTtsConfig cfg{};
    auto& k=cfg.model.kokoro;
    k.model="model.int8.onnx"; k.tokens="tokens.txt"; k.voices="voices.bin";
    k.data_dir="espeak-ng-data"; k.length_scale=1.f;
    cfg.model.provider="cpu"; cfg.model.num_threads=2;
    cfg.max_num_sentences=1; cfg.silence_scale=0.9f;
    auto* voice=SherpaOnnxCreateOfflineTts(&cfg);
    if(!voice) return 1;
    if(argc==2){
        std::string sample;
        if (!std::getline(std::cin, sample)) return 2;
        auto wav=render(voice,sample);
        FILE* out=std::fopen(argv[1],"wb");
        if(!out || wav.empty()) return 2;
        std::fwrite(wav.data(),1,wav.size(),out);
        std::fclose(out);
    } else {
        std::string line;
        while(std::getline(std::cin,line)){
            // Reply text can be personal. Keep just the current audio buffer.
            auto wav=render(voice,line);
            if(wav.empty())break;
            std::cout<<"ready"<<std::endl;
            std::string request;
            if(!std::getline(std::cin,request))break;
            if(request!="play")continue;
            if(!PlaySoundA(wav.data(),nullptr,SND_MEMORY|SND_SYNC|SND_NODEFAULT))break;
            std::cout<<"ok"<<std::endl;
        }
    }
    SherpaOnnxDestroyOfflineTts(voice);
}
