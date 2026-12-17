package online.usevibefy.mobile;

import androidx.media3.session.MediaSession.ControllerInfo;
import org.junit.Test;
import static org.junit.Assert.*;

public class LockScreenRecoveryTest {
 @Test public void frameworkCanLookUpTheColdSessionWithoutTrustingThePlaceholder() {
  assertFalse(HybridPlaybackService.knownController(-1,10345,false));
  assertTrue(HybridPlaybackService.legacyLookup(ControllerInfo.LEGACY_CONTROLLER_PACKAGE_NAME,
      -1,ControllerInfo.LEGACY_CONTROLLER_VERSION));
  assertFalse(HybridPlaybackService.legacyLookup("com.example.app",-1,ControllerInfo.LEGACY_CONTROLLER_VERSION));
  assertFalse(HybridPlaybackService.legacyLookup(ControllerInfo.LEGACY_CONTROLLER_PACKAGE_NAME,
      10346,ControllerInfo.LEGACY_CONTROLLER_VERSION));
  assertFalse(HybridPlaybackService.legacyLookup(ControllerInfo.LEGACY_CONTROLLER_PACKAGE_NAME,
      -1,ControllerInfo.LEGACY_CONTROLLER_VERSION+1));
 }

 @Test public void localAndTrustedControllersKeepAccess() {
  assertTrue(HybridPlaybackService.knownController(10345,10345,false));
  assertTrue(HybridPlaybackService.knownController(1000,10345,true));
  assertFalse(HybridPlaybackService.knownController(10346,10345,false));
 }

 @Test public void onlyOfferRecoveryForBlockedPausedPlaybackOnAndroid12() {
  assertTrue(ResumePrompt.shouldOffer(31,true,false));
  assertTrue(ResumePrompt.shouldOffer(32,true,false));
  assertFalse(ResumePrompt.shouldOffer(31,false,false));
  assertFalse(ResumePrompt.shouldOffer(31,true,true));
  assertFalse(ResumePrompt.shouldOffer(30,true,false));
  assertFalse(ResumePrompt.shouldOffer(33,true,false));
 }

 @Test public void batteryHelpIsOnlyShownOnXiaomiFamilyDevices() {
  assertTrue(MainActivity.xiaomiDevice("Xiaomi","Redmi"));
  assertTrue(MainActivity.xiaomiDevice("xiaomi","unknown"));
  assertTrue(MainActivity.xiaomiDevice("unknown","POCO"));
  assertFalse(MainActivity.xiaomiDevice("samsung","samsung"));
 }
}
