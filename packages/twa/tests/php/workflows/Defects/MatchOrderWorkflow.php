<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MatchOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $i = 0;
        $first = match ($i) {
            $i++ => 'a',
            default => 'b',
        };
        $j = 0;
        $second = match (1) {
            1, $j++ => 'a',
            default => 'b',
        };
        $x = 1;
        switch ($x) {
            case $x++:
                $third = 'first';
                break;
            default:
                $third = 'default';
        }

        return [$first, $second, $j, $third];
    }
}
