<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface(prefix: 'Subscription.')]
interface SubscriptionActivities
{
    #[ActivityMethod('sendWelcomeEmail')]
    public function sendWelcomeEmail(string $userId): void;

    #[ActivityMethod('sendEndOfTrialEmail')]
    public function sendEndOfTrialEmail(string $userId): void;

    #[ActivityMethod('chargeMonthlyFee')]
    public function chargeMonthlyFee(string $userId): void;

    #[ActivityMethod('sendMonthlyChargeEmail')]
    public function sendMonthlyChargeEmail(string $userId): void;

    #[ActivityMethod('processSubscriptionCancellation')]
    public function processSubscriptionCancellation(string $userId): void;

    #[ActivityMethod('sendSorryToSeeYouGoEmail')]
    public function sendSorryToSeeYouGoEmail(string $userId): void;
}
