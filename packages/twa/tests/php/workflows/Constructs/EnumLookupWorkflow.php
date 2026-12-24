<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EnumLookupWorkflow
{
    #[WorkflowMethod('EnumLookup')]
    public function run(string $value)
    {
                yield Workflow::timer(1);
                $known = Suit::from('s');
                $missing = Suit::tryFrom('x');
                try {
                    $given = Suit::from($value);
                } catch (\ValueError) {
                    return [$known->label(), $known->isRed(), $missing];
                }

                return [$given->label(2), $given->isRed(), Suit::tryFrom($value)?->name];
    }
}
