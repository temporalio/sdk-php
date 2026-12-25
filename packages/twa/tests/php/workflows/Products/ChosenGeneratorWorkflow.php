<?php

declare(strict_types=1);

namespace App\Products;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChosenGeneratorWorkflow
{
    #[WorkflowMethod('ChosenGenerator')]
    public function run(bool $isLong)
    {
        return yield $this->choose($isLong);
    }

    private function choose(bool $isLong): \Generator
    {
        if ($isLong) {
            return $this->wait(7, 'long');
        }

        return $this->wait(3, 'short');
    }

    private function wait(int $seconds, string $name): \Generator
    {
        yield Workflow::timer($seconds);

        return $name;
    }
}
