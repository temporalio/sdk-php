<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UpdateWorkflow
{
    private const ACTIVITY_COUNT = 2;

    private int $total = 0;

    #[WorkflowMethod('Update')]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->total > 0);

        return $this->total;
    }

    #[UpdateMethod('add')]
    public function add(int $amount)
    {
        $promises = [];
        for ($i = 0; $i < self::ACTIVITY_COUNT; ++$i) {
            $promises[] = Workflow::executeActivity(
                'price',
                [$i],
                ActivityOptions::new()->withStartToCloseTimeout('1 hour'),
                'int',
            );
        }
        $results = yield Promise::all($promises);
        $this->total += ($results[0] + $results[1]) * $amount;

        return $this->total;
    }

    #[UpdateValidatorMethod('add')]
    public function validateAdd(int $amount): void
    {
        if ($amount <= 0) {
            throw new ApplicationFailure('The amount must be positive', 'InvalidAmount', true);
        }
    }
}
