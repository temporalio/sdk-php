<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class ShortTimerFirst
{
    private string $first = '';

    #[Workflow\WorkflowMethod('Flow')]
    public function run()
    {
        $one = Workflow::async(function () {
            yield Workflow::timer(5);
            $this->first = $this->first ?: 'a';
        });
        $two = Workflow::async(function () {
            yield Workflow::timer(10);
            $this->first = $this->first ?: 'b';
        });
        yield $one;
        yield $two;
        if ($this->first === 'a') {
            yield Workflow::executeActivity('c', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        } else {
            yield Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
    }
}
