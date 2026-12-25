<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\LocalActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnicodeLocalWorkflow
{
    private string $grüße = '';

    #[WorkflowMethod('UnicodeLocal')]
    public function greet(string $name): \Generator
    {
        $wörter = [$name];
        $this->grüße = yield from $this->grüßen(...$wörter);

        return $this->grüße;
    }

    private function grüßen(string $name): \Generator
    {
        $greeting = Workflow::newActivityStub(LocalGreeting::class, LocalActivityOptions::new()->withStartToCloseTimeout(5));

        return yield $greeting->greet($name);
    }
}
