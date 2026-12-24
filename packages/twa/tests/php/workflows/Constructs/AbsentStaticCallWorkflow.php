<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentStaticCallWorkflow
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        try {
            return yield Workflow::executeActivity('a', [$name], ActivityOptions::new()->withStartToCloseTimeout(5));
        } catch (\Throwable $error) {
            \Vendor\Absent\Log::error("Subscription {$name} failed: " . $error->getMessage(), ['error' => $error]);
            $price = new \Vendor\Absent\Price(5, $name);
            yield Workflow::executeActivity('b', [$price, \Vendor\Absent\Price::parse($name)], ActivityOptions::new()->withStartToCloseTimeout(5));

            throw $error;
        }
    }
}
