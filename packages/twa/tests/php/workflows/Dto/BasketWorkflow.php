<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BasketWorkflow
{
    #[WorkflowMethod('Basket')]
    public function run(Basket $basket)
    {
        $texts = [];
        foreach ($basket->lines as $line) {
            $texts[] = yield from $this->text($line['name'], $line['units']);
        }

        return $texts;
    }

    private function text(string $name, int $units): \Generator
    {
        yield Workflow::timer($units);

        return "{$name} costs " . $units * 2;
    }
}
