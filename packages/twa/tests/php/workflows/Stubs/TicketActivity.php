<?php

declare(strict_types=1);

namespace App\Stubs;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface(prefix: 'Ticket.')]
interface TicketActivity
{
    #[ActivityMethod]
    public function pay(string $id, int $amount): string;

    #[ActivityMethod]
    public function send(string $id, string $text = 'Your ticket'): string;
}
