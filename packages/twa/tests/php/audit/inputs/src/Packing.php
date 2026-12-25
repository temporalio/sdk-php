<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Packing
{
    #[WorkflowMethod]
    public function run(Pallet $pallet)
    {
        foreach ($pallet->boxes as $box) {
            if ($this->isLoaded($box['name'], $box['units'])) {
                yield Workflow::executeActivity('pack', [$box['name']], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
            }
        }
    }

    private function isLoaded(string $name, int $units): bool
    {
        return $name !== '' && $units > 0;
    }
}
