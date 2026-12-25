<?php

declare(strict_types=1);

namespace Example\Cancelled;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Trial
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            $isTrial = yield Workflow::executeActivity('isTrial', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'bool');
            while (!$isTrial) {
                yield Workflow::timer(10);
            }
        } catch (CanceledFailure) {
            yield Workflow::asyncDetached(static function () {
                yield Workflow::executeActivity('sayGoodbye', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
            });
        }
    }
}
