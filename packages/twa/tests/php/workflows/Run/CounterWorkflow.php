<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CounterWorkflow
{
    #[WorkflowMethod]
    public function run(string $file): \Generator
    {
        $n = yield Workflow::sideEffect(static function () use ($file): int {
            $value = (int) file_get_contents($file) + 1;
            file_put_contents($file, (string) $value);

            return $value;
        });
        $x = yield Workflow::executeActivity('number', [], ActivityOptions::new()->withStartToCloseTimeout(5));

        return $n === $x;
    }
}
