<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CountedVotesWorkflow
{
    /** @var array<string, Vote> */
    private array $votes = [];

    #[WorkflowMethod]
    public function run(string $vote)
    {
        $this->votes['first'] = Vote::from($vote);
        $this->votes['second'] = Vote::from('up');
        yield Workflow::timer(1);
        $votes = $this->count();
        $absent = ['count' => null];
        $absent['count']++;

        return [$votes, $votes[Vote::Up->name] ?? 0, $votes[Vote::Down->name] ?? 0, $absent['count']];
    }

    private function count(): array
    {
        return array_reduce($this->votes, function (array $carry, Vote $vote) {
            if (!isset($carry[$vote->name])) {
                $carry[$vote->name] = 0;
            }

            $carry[$vote->name]++;

            return $carry;
        }, []);
    }
}
