#pragma once

#include "types.h"
#include <string>

namespace Netplay {

enum : s32
{
  // Maximum number of emulated controllers.
  MAX_PLAYERS = 2,

  // Maximum netplay prediction frames. 48 frames covers roughly 800 ms at
  // 60 Hz, so a 400 ms relay RTT still has a full RTT of jitter headroom
  // before GGPO stalls the emulation thread at its prediction barrier.
  MAX_ROLLBACK_FRAMES = 48,

  // Maximum length of a nickname
  MAX_NICKNAME_LENGTH = 128,

  // Maximum name of password for session
  MAX_SESSION_PASSWORD_LENGTH = 128,
};

enum : u8
{
  ENET_CHANNEL_CONTROL = 0,
  ENET_CHANNEL_GGPO = 1,

  NUM_ENET_CHANNELS,
};

// A 400 ms RTT is 24 frames at 60 Hz. Keep at least another RTT of
// headroom so normal relay jitter cannot hit GGPO's prediction barrier.
static_assert(MAX_ROLLBACK_FRAMES >= 48, "Netplay must tolerate 400 ms RTT plus jitter");

bool CreateSession(std::string nickname, s32 port, s32 max_players, std::string password);
bool JoinSession(std::string nickname, const std::string& hostname, s32 port, std::string password);

/// Supplies the game selected by the zero-config launcher. The guest still
/// verifies its serial and hash against the host before booting it.
void SetGamePathOverride(std::string path);

bool IsActive();

/// Frees up resources associated with the current netplay session.
/// Should only be called by System::ShutdownSystem().
void SystemDestroyed();

/// Runs the VM and netplay loop. when the netplay loop cancels it switches to normal execute mode.
void ExecuteNetplay();

void CollectInput(u32 slot, u32 bind, float value);

void SendChatMessage(const std::string_view& msg);

s32 GetPing();
u32 GetMaxPrediction();

/// Updates the throttle period, call when target emulation speed changes.
void UpdateThrottlePeriod();

} // namespace Netplay
