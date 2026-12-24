<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MatchArmsWorkflow
{
    private array $calls = [];

    #[WorkflowMethod]
    public function run()
    {
        $literals = match (true) {
            1 => 'int',
            '1', 'x' => 'text',
            default => 'none',
        };
        $calls = match (true) {
            $this->give(1), $this->give('x') => 'first',
            $this->give(true) => 'second',
            $this->give(true) => 'third',
        };
        $opposite = match (false) {
            0, '', null, [] => 'empty',
            $this->give(false) => 'false',
        };
        try {
            $unhandled = match (true) {
                1 => 'int',
            };
        } catch (\UnhandledMatchError) {
            $unhandled = 'error';
        }

        return [$literals, $calls, $opposite, $unhandled, $this->calls];
    }

    private function give(mixed $value): mixed
    {
        $this->calls[] = $value;

        return $value;
    }
}
