<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitValueWorkflow
{
    #[WorkflowMethod]
    public function run(bool $number): \Generator
    {
        $value = yield Workflow::await(static function () use ($number) {
            if ($number) {
                return 1;
            }

            return true;
        });

        return $value === true;
    }
}
