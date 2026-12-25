<?php

declare(strict_types=1);

namespace App;

use Carbon\CarbonInterval;
use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SubscriptionWorkflow
{
    private $account;

    public function __construct()
    {
        $this->account = Workflow::newActivityStub(
            SubscriptionActivities::class,
            ActivityOptions::new()->withScheduleToCloseTimeout(CarbonInterval::hours(1)),
        );
    }

    #[WorkflowMethod('Subscription')]
    public function subscribe(string $userId)
    {
        yield $this->account->sendWelcomeEmail($userId);

        try {
            $trialPeriod = true;
            while (true) {
                yield Workflow::timer(CarbonInterval::days(30));
                if ($trialPeriod) {
                    yield $this->account->sendEndOfTrialEmail($userId);
                    $trialPeriod = false;
                    continue;
                }

                yield $this->account->chargeMonthlyFee($userId);
                yield $this->account->sendMonthlyChargeEmail($userId);
            }
        } catch (CanceledFailure $e) {
            yield Workflow::asyncDetached(
                function () use ($userId) {
                    yield $this->account->processSubscriptionCancellation($userId);
                    yield $this->account->sendSorryToSeeYouGoEmail($userId);
                },
            );
        }
    }
}
