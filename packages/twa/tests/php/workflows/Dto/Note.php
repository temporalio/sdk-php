<?php

declare(strict_types=1);

namespace App\Dto;

final class Note
{
    public string $text;
    public array $tags = [];
    public Priority $priority = Priority::Low;
}
